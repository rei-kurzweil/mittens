use crate::ast::{
    AttributeSelector, Combinator, CompoundSelector, QueryAst, SelectorSequence, SimpleSelector,
};

pub trait QueryTreeAdapter {
    type NodeId: Copy + Eq;

    fn children_of(&self, node: Self::NodeId) -> Vec<Self::NodeId>;

    /// Visit `node`'s children in order until `visit` returns false; returns
    /// false if it stopped early. Override to avoid `children_of`'s allocation.
    fn visit_children(
        &self,
        node: Self::NodeId,
        visit: &mut dyn FnMut(Self::NodeId) -> bool,
    ) -> bool {
        self.children_of(node).into_iter().all(visit)
    }

    fn matches_type(&self, _node: Self::NodeId, _type_name: &str) -> bool {
        false
    }

    fn matches_id(&self, _node: Self::NodeId, _id: &str) -> bool {
        false
    }

    fn matches_guid(&self, _node: Self::NodeId, _guid: &str) -> bool {
        false
    }

    fn matches_name(&self, _node: Self::NodeId, _name: &str) -> bool {
        false
    }

    fn matches_class(&self, _node: Self::NodeId, _class_name: &str) -> bool {
        false
    }

    fn matches_attribute(&self, _node: Self::NodeId, attribute: &AttributeSelector) -> bool {
        if attribute.name == "name" {
            return attribute
                .value
                .as_deref()
                .map(|name| self.matches_name(_node, name))
                .unwrap_or(false);
        }
        false
    }
}

#[derive(Debug, Default)]
pub struct QueryEvaluator;

impl QueryEvaluator {
    /// Evaluate `ast` against `tree` rooted at `root`. Returns matches in
    /// DFS pre-order, including `root` itself if it matches.
    pub fn evaluate<T: QueryTreeAdapter>(
        tree: &T,
        root: T::NodeId,
        ast: &QueryAst,
    ) -> Vec<T::NodeId> {
        let mut out = Vec::new();
        for sequence in &ast.selector_groups {
            let mut path: Vec<T::NodeId> = Vec::new();
            collect(tree, root, sequence, &mut path, &mut out, false);
        }
        out
    }

    /// The first element `evaluate` would return, without walking the rest
    /// of the tree.
    pub fn first<T: QueryTreeAdapter>(
        tree: &T,
        root: T::NodeId,
        ast: &QueryAst,
    ) -> Option<T::NodeId> {
        let mut out = Vec::new();
        for sequence in &ast.selector_groups {
            let mut path: Vec<T::NodeId> = Vec::new();
            collect(tree, root, sequence, &mut path, &mut out, true);
            if let Some(&found) = out.first() {
                return Some(found);
            }
        }
        None
    }

    /// Whether `node` itself matches `ast` when the query is rooted at
    /// `node`. Only `node` is examined: ancestor segments are matched within
    /// the query's own path, which for the root is just `node`.
    pub fn matches_root<T: QueryTreeAdapter>(tree: &T, node: T::NodeId, ast: &QueryAst) -> bool {
        ast.selector_groups
            .iter()
            .any(|sequence| matches_with_path(tree, sequence, &[node]))
    }

    fn matches_compound<T: QueryTreeAdapter>(
        tree: &T,
        node: T::NodeId,
        compound: &CompoundSelector,
    ) -> bool {
        compound
            .simple_selectors
            .iter()
            .all(|selector| Self::matches_simple(tree, node, selector))
    }

    fn matches_simple<T: QueryTreeAdapter>(
        tree: &T,
        node: T::NodeId,
        selector: &SimpleSelector,
    ) -> bool {
        match selector {
            SimpleSelector::Universal => true,
            SimpleSelector::Type(type_name) => tree.matches_type(node, type_name),
            SimpleSelector::Id(id) => tree.matches_id(node, id),
            SimpleSelector::Guid(guid) => tree.matches_guid(node, guid),
            SimpleSelector::Name(name) => tree.matches_name(node, name),
            SimpleSelector::Class(class_name) => tree.matches_class(node, class_name),
            SimpleSelector::Attribute(attribute) => tree.matches_attribute(node, attribute),
        }
    }
}

/// DFS pre-order. With `first_only`, stops at the first match and returns
/// false; otherwise always returns true.
fn collect<T: QueryTreeAdapter>(
    tree: &T,
    node: T::NodeId,
    sequence: &SelectorSequence,
    path: &mut Vec<T::NodeId>,
    out: &mut Vec<T::NodeId>,
    first_only: bool,
) -> bool {
    path.push(node);
    let mut keep_going = true;
    if matches_with_path::<T>(tree, sequence, path) {
        out.push(node);
        keep_going = !first_only;
    }
    if keep_going {
        keep_going = tree.visit_children(node, &mut |child| {
            collect(tree, child, sequence, path, out, first_only)
        });
    }
    path.pop();
    keep_going
}

/// `path` is the chain of ancestors from the query root down to (and including)
/// the candidate node. The candidate is `path[path.len() - 1]`.
fn matches_with_path<T: QueryTreeAdapter>(
    tree: &T,
    sequence: &SelectorSequence,
    path: &[T::NodeId],
) -> bool {
    let segs = &sequence.segments;
    if segs.is_empty() || path.is_empty() {
        return false;
    }
    let last = segs.len() - 1;
    let candidate = path[path.len() - 1];
    if !QueryEvaluator::matches_compound(tree, candidate, &segs[last].compound) {
        return false;
    }

    // Walk earlier segments backward through ancestors in `path`.
    // The combinator on segs[i+1] describes how segs[i+1] relates to segs[i].
    let mut path_cursor: isize = path.len() as isize - 1;
    for i in (0..last).rev() {
        let combinator = segs[i + 1].combinator.unwrap_or(Combinator::Descendant);
        match combinator {
            Combinator::Child => {
                path_cursor -= 1;
                if path_cursor < 0 {
                    return false;
                }
                if !QueryEvaluator::matches_compound(
                    tree,
                    path[path_cursor as usize],
                    &segs[i].compound,
                ) {
                    return false;
                }
            }
            Combinator::Descendant => {
                path_cursor -= 1;
                let mut found = false;
                while path_cursor >= 0 {
                    if QueryEvaluator::matches_compound(
                        tree,
                        path[path_cursor as usize],
                        &segs[i].compound,
                    ) {
                        found = true;
                        break;
                    }
                    path_cursor -= 1;
                }
                if !found {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{CompoundSelector, SelectorSegment, SelectorSequence, SimpleSelector};

    /// Toy tree adapter for combinator tests.
    /// Nodes are indices into a fixed slice of `(parent, type, name)`.
    struct ToyTree {
        nodes: Vec<(Option<usize>, &'static str, &'static str)>,
    }

    impl QueryTreeAdapter for ToyTree {
        type NodeId = usize;
        fn children_of(&self, node: usize) -> Vec<usize> {
            self.nodes
                .iter()
                .enumerate()
                .filter(|(_, (p, _, _))| *p == Some(node))
                .map(|(i, _)| i)
                .collect()
        }
        fn matches_type(&self, node: usize, type_name: &str) -> bool {
            self.nodes[node].1 == type_name
        }
        fn matches_name(&self, node: usize, name: &str) -> bool {
            self.nodes[node].2 == name
        }
    }

    fn type_seg(t: &'static str, comb: Option<Combinator>) -> SelectorSegment {
        SelectorSegment {
            combinator: comb,
            compound: CompoundSelector {
                simple_selectors: vec![SimpleSelector::Type(t.into())],
            },
        }
    }

    /// Build tree:
    ///   0 root(Root)
    ///   ├─ 1 a(A)
    ///   │  └─ 2 b(B)
    ///   │     └─ 3 c(C)
    ///   └─ 4 a2(A)
    ///      └─ 5 c(C)            // C direct child of A
    fn build_tree() -> ToyTree {
        ToyTree {
            nodes: vec![
                (None, "Root", "root"),
                (Some(0), "A", "a"),
                (Some(1), "B", "b"),
                (Some(2), "C", "c"),
                (Some(0), "A", "a2"),
                (Some(4), "C", "c2"),
            ],
        }
    }

    #[test]
    fn child_combinator_filters_indirect_descendants() {
        let tree = build_tree();
        let ast = QueryAst {
            selector_groups: vec![SelectorSequence {
                segments: vec![type_seg("A", None), type_seg("C", Some(Combinator::Child))],
            }],
        };
        let matches = QueryEvaluator::evaluate(&tree, 0, &ast);
        // C node 3 is a grandchild of A — should NOT match A > C.
        // C node 5 is a direct child of A — should match.
        assert_eq!(matches, vec![5]);
    }

    #[test]
    fn descendant_combinator_matches_at_any_depth() {
        let tree = build_tree();
        let ast = QueryAst {
            selector_groups: vec![SelectorSequence {
                segments: vec![
                    type_seg("A", None),
                    type_seg("C", Some(Combinator::Descendant)),
                ],
            }],
        };
        let mut matches = QueryEvaluator::evaluate(&tree, 0, &ast);
        matches.sort();
        assert_eq!(matches, vec![3, 5]);
    }

    #[test]
    fn single_segment_matches_all_descendants() {
        let tree = build_tree();
        let ast = QueryAst {
            selector_groups: vec![SelectorSequence {
                segments: vec![type_seg("A", None)],
            }],
        };
        let mut matches = QueryEvaluator::evaluate(&tree, 0, &ast);
        matches.sort();
        assert_eq!(matches, vec![1, 4]);
    }

    #[test]
    fn first_is_the_first_evaluate_result_and_stops_walking() {
        use std::cell::Cell;
        struct Counting(ToyTree, Cell<usize>);
        impl QueryTreeAdapter for Counting {
            type NodeId = usize;
            fn children_of(&self, node: usize) -> Vec<usize> {
                self.1.set(self.1.get() + 1);
                self.0.children_of(node)
            }
            fn matches_type(&self, node: usize, type_name: &str) -> bool {
                self.0.matches_type(node, type_name)
            }
        }
        let tree = Counting(build_tree(), Cell::new(0));
        let groups = |types: &[&'static str]| QueryAst {
            selector_groups: types
                .iter()
                .map(|&t| SelectorSequence { segments: vec![type_seg(t, None)] })
                .collect(),
        };
        for types in [&["A"][..], &["C"], &["Missing", "C", "A"], &["Missing"]] {
            let ast = groups(types);
            let all = QueryEvaluator::evaluate(&tree, 0, &ast);
            assert_eq!(QueryEvaluator::first(&tree, 0, &ast), all.first().copied());
        }
        // "A" matches node 1 straight under the root: only the root's children are listed.
        tree.1.set(0);
        assert_eq!(QueryEvaluator::first(&tree, 0, &groups(&["A"])), Some(1));
        assert_eq!(tree.1.get(), 1);
    }

    #[test]
    fn matches_root_examines_only_the_root() {
        let tree = build_tree();
        let ast = |segments| QueryAst { selector_groups: vec![SelectorSequence { segments }] };
        assert!(QueryEvaluator::matches_root(&tree, 1, &ast(vec![type_seg("A", None)])));
        // A descendant matching does not count.
        assert!(!QueryEvaluator::matches_root(&tree, 0, &ast(vec![type_seg("A", None)])));
        // Ancestor segments only see the query's own path, as in `evaluate`.
        let a_c = ast(vec![type_seg("A", None), type_seg("C", Some(Combinator::Child))]);
        assert!(!QueryEvaluator::matches_root(&tree, 5, &a_c));
        assert_eq!(QueryEvaluator::evaluate(&tree, 5, &a_c), Vec::<usize>::new());
    }
}
