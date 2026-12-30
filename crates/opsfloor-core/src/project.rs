//! Which project a folder belongs to.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The name of the main folder of the Git repository that `folder` is in. A worktree belongs to the repository that it was made
/// from. `None` when the folder is in no repository, or is gone.
///
/// It reads the `.git` folder or file, and runs no program.
#[must_use]
pub fn of_folder(folder: &Path) -> Option<String> {
    // A folder that is gone has no project, even when one above it is still in a repository
    if !folder.is_dir() {
        return None;
    }
    // A link, a short name of Windows or another case would give another name. Windows gives the result a prefix, `\\\\?\\`, that does no
    // harm here: only names are taken from it, and `join` knows it
    let folder = fs::canonicalize(folder).unwrap_or_else(|_why| folder.to_owned());
    let main = folder.ancestors().find_map(main_folder)?;
    Some(main.file_name()?.to_string_lossy().into_owned())
}

/// The main folder of the repository whose top is `top`. `None` when it is not the top of one.
fn main_folder(top: &Path) -> Option<PathBuf> {
    let git = top.join(".git");
    if git.is_dir() {
        return git.join("HEAD").exists().then(|| top.to_owned());
    }
    // In a worktree and in a submodule, `.git` is a file that names the real one
    let pointer = fs::read_to_string(&git).ok()?;
    let real = top.join(pointer.strip_prefix("gitdir:")?.trim());
    let Ok(common) = fs::read_to_string(real.join("commondir")) else {
        // A submodule is a repository of its own
        return real.join("HEAD").exists().then(|| top.to_owned());
    };
    let common = fs::canonicalize(real.join(common.trim())).ok()?;
    let name = common.file_name()?.to_str()?;
    if [".git", ".bare"].contains(&name) {
        common.parent().map(Path::to_owned)
    } else {
        // A bare repository has no main folder, so its own one gives the name: `project.git`
        Some(common.with_file_name(name.strip_suffix(".git").unwrap_or(name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(file: &Path, text: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn repository(top: &Path) {
        write(&top.join(".git/HEAD"), "ref: refs/heads/main\n");
    }

    #[test]
    fn a_folder_deep_in_a_repository_belongs_to_it() {
        let root = tempfile::tempdir().unwrap();
        let top = root.path().join("lighthouse");
        repository(&top);
        fs::create_dir_all(top.join("src/lamp")).unwrap();
        assert_eq!(of_folder(&top).as_deref(), Some("lighthouse"));
        assert_eq!(
            of_folder(&top.join("src/lamp")).as_deref(),
            Some("lighthouse")
        );
    }

    #[test]
    fn a_worktree_belongs_to_the_repository_it_was_made_from() {
        let root = tempfile::tempdir().unwrap();
        let top = root.path().join("lighthouse");
        repository(&top);
        let real = top.join(".git/worktrees/lamp");
        write(&real.join("HEAD"), "ref: refs/heads/lamp\n");
        write(&real.join("commondir"), "../..\n");
        // One beside the repository with a full path, and one inside it with a relative path
        let beside = root.path().join("lamp");
        write(
            &beside.join(".git"),
            &format!("gitdir: {}\n", real.display()),
        );
        let inside = top.join(".claude/worktrees/lamp");
        write(
            &inside.join(".git"),
            "gitdir: ../../../.git/worktrees/lamp\n",
        );
        for worktree in [beside, inside] {
            assert_eq!(of_folder(&worktree).as_deref(), Some("lighthouse"));
        }
    }

    #[test]
    fn a_worktree_of_a_bare_repository_has_its_name() {
        for (bare, name) in [
            ("lighthouse.git", "lighthouse"),
            ("light.house", "light.house"),
            ("lighthouse/.bare", "lighthouse"),
        ] {
            let root = tempfile::tempdir().unwrap();
            let real = root.path().join(bare).join("worktrees/lamp");
            write(&real.join("commondir"), "../..\n");
            let worktree = root.path().join("lamp");
            write(
                &worktree.join(".git"),
                &format!("gitdir: {}\n", real.display()),
            );
            assert_eq!(of_folder(&worktree).as_deref(), Some(name));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_repository_that_is_opened_through_a_link_keeps_its_name() {
        let root = tempfile::tempdir().unwrap();
        let top = root.path().join("lighthouse");
        repository(&top);
        let link = root.path().join("link");
        std::os::unix::fs::symlink(&top, &link).unwrap();
        assert_eq!(of_folder(&link).as_deref(), Some("lighthouse"));
    }

    #[cfg(windows)]
    #[test]
    fn a_repository_that_is_opened_in_another_case_keeps_its_name() {
        let root = tempfile::tempdir().unwrap();
        repository(&root.path().join("lighthouse"));
        let folder = root.path().join("LightHouse");
        assert_eq!(of_folder(&folder).as_deref(), Some("lighthouse"));
    }

    #[test]
    fn a_submodule_is_a_project_of_its_own() {
        let root = tempfile::tempdir().unwrap();
        let top = root.path().join("lighthouse");
        repository(&top);
        write(&top.join(".git/modules/lamp/HEAD"), "x\n");
        write(&top.join("lamp/.git"), "gitdir: ../.git/modules/lamp\n");
        assert_eq!(of_folder(&top.join("lamp")).as_deref(), Some("lamp"));
    }

    #[test]
    fn a_folder_that_is_gone_or_in_no_repository_has_no_project() {
        let root = tempfile::tempdir().unwrap();
        let top = root.path().join("lighthouse");
        repository(&top);
        assert_eq!(of_folder(&top.join("gone")), None);

        // An empty `.git` makes no repository. The folder of the test itself is in none either
        let plain = root.path().join("plain");
        fs::create_dir_all(plain.join(".git")).unwrap();
        assert_eq!(of_folder(&plain), None);
    }
}
