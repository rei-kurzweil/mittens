//! Build compact render palettes once, after rest-height normalization has
//! consumed the authored joint indices. The glTF document keeps the full rig.
use super::{ImportedMesh, ImportedSkin};

pub(super) fn compact(
    doc: &gltf::Document,
    meshes: &mut [ImportedMesh],
    skins: &mut [ImportedSkin],
) -> Result<(), String> {
    if skins.is_empty() {
        return Ok(());
    }

    let mut mesh_skins = vec![Vec::new(); doc.meshes().len()];
    for node in doc.nodes() {
        if let (Some(mesh), Some(skin)) = (node.mesh(), node.skin()) {
            let users = &mut mesh_skins[mesh.index()];
            if !users.contains(&skin.index()) {
                users.push(skin.index());
            }
        }
    }

    // One mesh resource can serve several skins. Those skins must agree on
    // its slot numbering, including across chains of shared mesh references.
    let mut groups: Vec<_> = (0..skins.len()).collect();
    for users in &mesh_skins {
        if let Some((&first, others)) = users.split_first() {
            let group = find_group(&mut groups, first);
            for &skin in others {
                let other = find_group(&mut groups, skin);
                groups[other] = group;
            }
        }
    }
    for skin in 0..groups.len() {
        groups[skin] = find_group(&mut groups, skin);
    }

    // The same vertex stream must be valid for the shortest skin that uses it.
    let mesh_bindings: Vec<_> = mesh_skins
        .iter()
        .map(|users| {
            let first = *users.first()?;
            let limit = users.iter().map(|&skin| skins[skin].joints.len()).min()?;
            Some((groups[first], limit))
        })
        .collect();
    let mut used = vec![Vec::new(); skins.len()];
    for imported in meshes.iter() {
        let Some((group, limit)) = mesh_bindings[imported.source_mesh_index] else {
            continue;
        };
        let Some(mesh) = &imported.mesh else {
            continue;
        };
        let (Some(joints), Some(weights)) = (&mesh.joints0, &mesh.weights0) else {
            continue;
        };
        let slots = &mut used[group];
        slots.resize(slots.len().max(limit), false);
        for (joints, weights) in joints.iter().zip(weights) {
            for (&joint, &weight) in joints.iter().zip(weights) {
                if weight != 0.0 {
                    let index = usize::from(joint);
                    if index >= limit {
                        return Err(format!(
                            "mesh '{}' weights joint {} but a skin binding has only {} joints",
                            imported.key, joint, limit,
                        ));
                    }
                    slots[index] = true;
                }
            }
        }
    }

    // A skin can have only zero-weight vertices even when another skin
    // in its sharing group uses higher slots. Keep a padding entry for it.
    for (skin, &group) in skins.iter().zip(&groups) {
        let slots = &mut used[group];
        if !slots.is_empty() && !slots.iter().take(skin.joints.len()).any(|&used| used) {
            slots[0] = true;
        }
    }

    let remaps: Vec<_> = used
        .iter()
        .map(|slots| {
            let mut compact = 0;
            slots
                .iter()
                .map(|&used| {
                    if used {
                        let index = compact;
                        compact += 1;
                        index as u16
                    } else {
                        0
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect();

    for imported in meshes.iter_mut() {
        let Some((group, _)) = mesh_bindings[imported.source_mesh_index] else {
            continue;
        };
        let Some(mesh) = &mut imported.mesh else {
            continue;
        };
        let (Some(joints), Some(weights)) = (&mut mesh.joints0, &mesh.weights0) else {
            continue;
        };
        let remap = &remaps[group];
        for (joints, weights) in joints.iter_mut().zip(weights) {
            for (joint, &weight) in joints.iter_mut().zip(weights) {
                // The shader fetches padding entries too, so they need an
                // in-range index even though their weights are zero.
                *joint = if weight == 0.0 {
                    0
                } else {
                    remap[usize::from(*joint)]
                };
            }
        }
    }

    for (skin, group) in skins.iter_mut().zip(groups) {
        let used = &used[group];
        if !used.is_empty() {
            retain_slots(&mut skin.joints, used);
            retain_slots(&mut skin.inverse_bind_matrices, used);
        }
    }
    Ok(())
}

fn find_group(groups: &mut [usize], mut skin: usize) -> usize {
    while skin != groups[skin] {
        let parent = groups[skin];
        groups[skin] = groups[parent];
        skin = parent;
    }
    skin
}

fn retain_slots<T>(slots: &mut Vec<T>, used: &[bool]) {
    let mut index = 0;
    slots.retain(|_| {
        let keep = used.get(index).copied().unwrap_or(false);
        index += 1;
        keep
    });
}

#[cfg(test)]
mod tests;
