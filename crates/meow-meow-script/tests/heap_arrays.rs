//! Arrays are heap objects like tables (docs/task/meowbyte.md, step 4):
//! `let b = a` aliases, closures see mutation, and values reach the host as
//! plain copies.
//!
//! Every script runs on both evaluators, the tree walker and the meowbyte VM.
use meow_meow_script::vm::Vm;
use meow_meow_script::{Hostless, Runtime, Value};

fn run(source: &str) {
    let runtime = Runtime::standard();
    let mut session = runtime.session(Hostless);
    if let Err(error) = session.eval(source) {
        panic!("tree walker: {error:?}\n--- source ---{source}");
    }
    if let Err(error) = Vm::new().eval(source) {
        panic!("vm: {error}\n--- source ---{source}");
    }
}

#[test]
fn assigning_an_array_shares_it() {
    run(r#"
        let a = [1, 2]
        let b = a
        a.push(3)
        assert(len(b) == 3, "b is the same array")
        b[0] = 10
        assert(a[0] == 10, "writes through either name")
    "#);
}

#[test]
fn arrays_passed_to_functions_and_stored_in_tables_are_shared() {
    run(r#"
        fn add_to(list, value) { list.push(value) }
        let items = []
        add_to(items, 1)
        let holder = { list = items }
        holder.list.push(2)
        assert(len(items) == 2, "function and table field share the array")
    "#);
}

#[test]
fn a_closure_sees_later_pushes_to_a_captured_array() {
    run(r#"
        let seen = []
        fn count() { return len(seen) }
        seen.push("a")
        seen.push("b")
        assert(count() == 2, "the closure reads the live array")
    "#);
}

#[test]
fn index_assignment_checks_bounds() {
    let runtime = Runtime::standard();
    let mut session = runtime.session(Hostless);
    let error = session.eval("let xs = [1]\nxs[3] = 2").unwrap_err();
    assert!(format!("{error:?}").contains("out of range"), "{error:?}");
    let error = Vm::new().eval("let xs = [1]\nxs[3] = 2").unwrap_err();
    assert!(error.contains("out of range"), "{error}");
}

#[test]
fn arrays_compare_by_contents() {
    run(r#"
        let a = [1, [2, 3]]
        let b = [1, [2, 3]]
        assert(a == b, "same contents are equal")
        assert(a != [1, [2, 4]], "different contents are not")
    "#);
}

#[test]
fn a_loop_visits_the_items_present_when_it_started() {
    run(r#"
        let xs = [1, 2]
        let visits = 0
        for x in xs {
            visits = visits + 1
            xs.push(x)
        }
        assert(visits == 2, "pushes during the loop are not visited")
        assert(len(xs) == 4, "but they happened")
    "#);
}

#[test]
fn results_reach_the_host_as_plain_arrays_and_tables() {
    let runtime = Runtime::standard();
    let mut session = runtime.session(Hostless);
    let value = session
        .eval("let xs = [1, { y = [2] }]\nxs")
        .unwrap()
        .value;
    let compiled = Vm::new().eval("let xs = [1, { y = [2] }]\nxs").unwrap();
    assert_eq!(compiled, value, "the VM returns the same plain value");
    let Some(Value::Array(items)) = value else {
        panic!("expected a plain array, got {value:?}");
    };
    assert_eq!(items[0], Value::Number(1.0));
    let Value::Map(fields) = &items[1] else {
        panic!("expected a plain table, got {:?}", items[1]);
    };
    assert_eq!(fields.get("y"), Some(&Value::Array(vec![Value::Number(2.0)])));
}

#[test]
fn range_and_math_results_are_arrays_scripts_can_extend() {
    run(r#"
        let xs = range(3)
        xs.push(3)
        assert(len(xs) == 4, "range result is a heap array")
        let c = Math.cross([1, 0, 0], [0, 1, 0])
        assert(c == [0, 0, 1], "cross product")
    "#);
}
