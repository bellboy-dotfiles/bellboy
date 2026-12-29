// Copyright 2021, Bellboy maintainers.
// This file is part of the [Bellboy project](https://github.com/bellboy-dotfiles/bellboy).
//
// Bellboy is free software: you can redistribute it and/or modify it under the terms of the GNU
// General Public License as published by the Free Software Foundation, either version 3 of the
// License, or (at your option) any later version.
//
// Bellboy is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without
// even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
// General Public License for more details.
//
// You should have received a copy of the GNU General Public License along with Bellboy.  If not,
// see <https://www.gnu.org/licenses/>.
use lifetime::{IntoStatic, ToBorrowed};
use std::{
    borrow::Cow,
    convert::Infallible,
    ffi::OsStr,
    fmt::Debug,
    path::{Path, PathBuf},
    process::Command,
    str::FromStr,
};
use thiserror::Error as ThisError;

pub use cli::GitCli;

pub trait GitTrait
where
    Self: Debug,
{
    type Repo: GitRepoTrait;

    fn exists(
        &self,
        path: &Path,
        repo_kind: GitRepoKind,
    ) -> Result<Result<(), GitExistCheckFailure>, GitExistError>;

    fn init(&self, path: &Path, repo_kind: GitRepoKind) -> Result<(), GitInitError>;

    fn clone(
        &self,
        path: &Path,
        source: RepoSource<'_>,
        repo_kind: GitRepoKind,
    ) -> Result<(), GitCloneError>;

    fn open_repo(&self, options: OpenRepoOptions<'_>) -> Result<Self::Repo, OpenRepoError>;
}

pub trait GitRepoTrait {
    type ListFilesIter: Iterator<Item = PathBuf>;

    fn run_cmd<T>(&self, cmd: Command, f: impl FnOnce(Command) -> T) -> T;
    fn set_excludes_file(&mut self, path: Option<&Path>) -> Result<(), GitSetExcludeFileError>;
    fn list_files(&self) -> Result<Self::ListFilesIter, GitListFilesError>;
    fn reset(&mut self) -> Result<(), GitResetError>;
    fn restore(&mut self) -> Result<(), GitRestoreError>;
}

pub enum OpenRepoOptions<'a> {
    Bare {
        repo_path: &'a Path,
        work_tree_path: &'a Path,
    },
    Normal {
        work_tree_path: &'a Path,
    },
}

// TODO: Consider using the `enum_dispatch` crate.
#[derive(Debug)]
pub enum DynGit {
    Cli(GitCli),
}

pub enum DynGitRepo {
    Cli(<GitCli as GitTrait>::Repo),
}

impl DynGit {
    pub(crate) fn standalone_root_exists(
        &self,
        path: &Path,
    ) -> Result<Result<(), GitExistCheckFailure>, GitExistError> {
        match self {
            Self::Cli(cli) => cli.exists_with_root_check(path, GitRepoKind::Normal, true),
        }
    }
}

impl GitTrait for DynGit {
    type Repo = DynGitRepo;

    fn exists(
        &self,
        path: &Path,
        repo_kind: GitRepoKind,
    ) -> Result<Result<(), GitExistCheckFailure>, GitExistError> {
        match self {
            Self::Cli(cli) => cli.exists(path, repo_kind),
        }
    }

    fn init(&self, path: &Path, repo_kind: GitRepoKind) -> Result<(), GitInitError> {
        match self {
            Self::Cli(cli) => cli.init(path, repo_kind),
        }
    }

    fn clone(
        &self,
        path: &Path,
        source: RepoSource<'_>,
        repo_kind: GitRepoKind,
    ) -> Result<(), GitCloneError> {
        match self {
            Self::Cli(cli) => cli.clone(path, source, repo_kind),
        }
    }

    fn open_repo(&self, options: OpenRepoOptions<'_>) -> Result<Self::Repo, OpenRepoError> {
        match self {
            Self::Cli(cli) => Ok(DynGitRepo::Cli(cli.open_repo(options)?)),
        }
    }
}

impl GitRepoTrait for DynGitRepo {
    type ListFilesIter = Box<dyn Iterator<Item = PathBuf>>;

    fn run_cmd<T>(&self, cmd: Command, f: impl FnOnce(Command) -> T) -> T {
        match self {
            Self::Cli(cli) => cli.run_cmd(cmd, f),
        }
    }

    fn set_excludes_file(&mut self, path: Option<&Path>) -> Result<(), GitSetExcludeFileError> {
        match self {
            Self::Cli(cli) => cli.set_excludes_file(path),
        }
    }

    fn list_files(&self) -> Result<Self::ListFilesIter, GitListFilesError> {
        match self {
            Self::Cli(cli) => cli.list_files(),
        }
    }

    fn reset(&mut self) -> Result<(), GitResetError> {
        match self {
            Self::Cli(cli) => cli.reset(),
        }
    }

    fn restore(&mut self) -> Result<(), GitRestoreError> {
        match self {
            Self::Cli(cli) => cli.restore(),
        }
    }
}

#[derive(Clone, Debug, ToBorrowed, IntoStatic)]
pub struct RepoSource<'a>(Cow<'a, str>);

impl AsRef<OsStr> for RepoSource<'_> {
    fn as_ref(&self) -> &OsStr {
        let Self(inner) = self;
        OsStr::new(inner.as_ref())
    }
}

impl FromStr for RepoSource<'static> {
    type Err = Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Cow::Owned(s.to_string())))
    }
}

#[derive(Debug, ThisError)]
#[error("failed to check that a Git repo exists at {}: {op}", path.display())]
pub struct GitExistError {
    op: Cow<'static, str>,
    path: PathBuf,
    source: Option<anyhow::Error>,
}

#[derive(Debug, ThisError)]
#[error("expected {expected:?}, got {actual:?}")]
pub struct GitExistCheckFailure {
    expected: GitRepoKind,
    actual: Option<GitRepoKind>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GitRepoKind {
    Normal,
    Bare,
}

#[derive(Debug, ThisError)]
#[error("failed to clone Git repo from {source:?} into {}: {op}", path.display())]
pub struct GitInitError {
    op: Cow<'static, str>,
    path: PathBuf,
    source: Option<anyhow::Error>,
}

#[derive(Debug, ThisError)]
#[error("failed to clone Git repo from {source:?} into {}: {op}", path.display())]
pub struct GitCloneError {
    op: Cow<'static, str>,
    path: PathBuf,
    source: Option<anyhow::Error>,
}

const EXCLUDES_FILE_CONFIG_PATH: &str = "core.excludesFile";

#[derive(Debug, ThisError)]
#[error("failed to set `{}` config", EXCLUDES_FILE_CONFIG_PATH)]
pub struct GitSetExcludeFileError(#[from] anyhow::Error);

#[derive(Debug, ThisError)]
#[error("failed to open repo at {}", path.display())]
pub struct OpenRepoError {
    path: PathBuf,
    source: anyhow::Error,
}

#[derive(Debug, ThisError)]
#[error("failed to list files")]
pub struct GitListFilesError {
    source: anyhow::Error,
}

#[derive(Debug, ThisError)]
#[error("failed to discard staged changes")]
pub struct GitResetError {
    #[from]
    source: anyhow::Error,
}

#[derive(Debug, ThisError)]
#[error("failed to restore work tree")]
pub struct GitRestoreError {
    #[from]
    source: anyhow::Error,
}

fn prep_cmd(cmd: &mut Command, git_work_tree_path: &Path, git_dir_path: &Path) {
    cmd.envs([
        ("GIT_WORK_TREE", git_work_tree_path.as_os_str()),
        ("GIT_DIR", git_dir_path.as_os_str()),
    ]);
}

mod cli {
    use super::{
        prep_cmd, GitCloneError, GitExistCheckFailure, GitExistError, GitInitError,
        GitListFilesError, GitRepoKind, GitRepoTrait, GitResetError, GitRestoreError,
        GitSetExcludeFileError, GitTrait, OpenRepoError, OpenRepoOptions, RepoSource,
        EXCLUDES_FILE_CONFIG_PATH,
    };
    use crate::runner::{
        canonicalize_path, cmd_failure_err, cmd_failure_res,
        dirs::{current_dir, set_current_dir},
    };
    use anyhow::{anyhow, ensure, Context};
    use std::{
        ffi::OsStr,
        io::{BufRead, Cursor},
        path::{Path, PathBuf},
        process::{Command, Output, Stdio},
    };

    // TODO: use `GIT_REFLOG_ACTION` for logging niceness

    #[derive(Debug)]
    pub struct GitCli;

    #[derive(Debug)]
    pub struct GitCliRepo {
        work_tree_path: PathBuf,
        repo_path: PathBuf,
    }

    // `rev-parse` reports the repository kind followed by the path from its root.
    fn parse_repo_root(output: &str, require_root: bool) -> anyhow::Result<GitRepoKind> {
        let mut lines = output.lines();
        let bare = lines
            .next()
            .unwrap_or_default()
            .trim()
            .parse::<bool>()
            .context("failed to parse repository kind")?;
        let prefix = lines.next().unwrap_or_default();
        ensure!(
            !require_root || bare || prefix.is_empty(),
            "path is a sub-folder of a Git repository; register its root instead"
        );
        Ok(if bare {
            GitRepoKind::Bare
        } else {
            GitRepoKind::Normal
        })
    }

    #[cfg(test)]
    mod tests {
        use super::{parse_repo_root, GitRepoKind};

        #[test]
        fn repo_root_registration_accepts_roots_and_rejects_subfolders() {
            for output in ["false\n\n", "false\r\n\r\n"] {
                assert_eq!(parse_repo_root(output, true).unwrap(), GitRepoKind::Normal);
            }
            for output in [
                "false\nsrc/\n",
                "false\nsrc/nested/\n",
                "false\r\nspace dir/\r\n",
            ] {
                assert!(parse_repo_root(output, true)
                    .unwrap_err()
                    .to_string()
                    .contains("register its root"));
            }
        }

        #[test]
        fn repo_root_general_exists_preserves_subfolder_behavior() {
            for output in ["false\n", "false\nsrc/\n", "false\r\nsrc/nested/\r\n"] {
                assert_eq!(parse_repo_root(output, false).unwrap(), GitRepoKind::Normal);
            }
            assert_eq!(parse_repo_root("true\n", false).unwrap(), GitRepoKind::Bare);
            assert!(parse_repo_root("not-a-bool\n", false).is_err());
        }
    }

    impl GitCli {
        pub(super) fn exists_with_root_check(
            &self,
            path: &Path,
            expected_repo_kind: GitRepoKind,
            require_root: bool,
        ) -> Result<Result<(), GitExistCheckFailure>, GitExistError> {
            let err = |op, source| GitExistError {
                op,
                path: path.to_owned(),
                source,
            };

            let mut command = Command::new("git");
            command.args::<_, &OsStr>([
                "-C".as_ref(),
                path.as_ref(),
                "rev-parse".as_ref(),
                "--is-bare-repository".as_ref(),
            ]);
            if require_root {
                command.arg("--show-prefix");
            }
            let Output {
                stdout,
                stderr,
                status,
            } = command.output().map_err(|e| {
                err(
                    "unable to spawn command".into(),
                    Some(anyhow::Error::new(e)),
                )
            })?;

            let parse_std = |channel_name, channel| {
                String::from_utf8(channel).map_err(|e| {
                    err(
                        format!("failed to parse `rev-parse`'s `{}` as UTF-8", channel_name,)
                            .into(),
                        Some(anyhow::Error::new(e)),
                    )
                })
            };

            let stderr = parse_std("stderr", stderr)?;

            let actual = if status.code() == Some(128) && stderr.contains("not a git repository") {
                // TODO: how to make this `None` check more stable?
                None
            } else if let Some(err_msg) = cmd_failure_err(status) {
                return Err(err(err_msg, None));
            } else {
                let found = parse_repo_root(&parse_std("stdout", stdout)?, require_root).map_err(
                    |source| err("failed to validate Git repo root".into(), Some(source)),
                )?;
                Some(found)
            };

            Ok(if Some(expected_repo_kind) == actual {
                Ok(())
            } else {
                Err(GitExistCheckFailure {
                    expected: expected_repo_kind,
                    actual,
                })
            })
        }
    }

    impl GitTrait for GitCli {
        type Repo = GitCliRepo;

        fn exists(
            &self,
            path: &Path,
            expected_repo_kind: GitRepoKind,
        ) -> Result<Result<(), GitExistCheckFailure>, GitExistError> {
            self.exists_with_root_check(path, expected_repo_kind, false)
        }

        fn init(&self, path: &Path, repo_kind: GitRepoKind) -> Result<(), super::GitInitError> {
            let err = |op, source| GitInitError {
                op,
                path: path.to_owned(),
                source,
            };
            let mut git_cmd = Command::new("git");
            git_cmd.args::<_, &OsStr>(["init".as_ref(), path.as_ref()]);
            match repo_kind {
                GitRepoKind::Normal => (),
                GitRepoKind::Bare => {
                    git_cmd.arg("--bare");
                }
            }

            let status = git_cmd
                .status()
                .map_err(|e| err("spawn command".into(), Some(anyhow::Error::new(e))))?;

            if let Some(err_msg) = cmd_failure_err(status) {
                Err(err(err_msg, None))
            } else {
                Ok(())
            }
        }

        fn clone(
            &self,
            path: &Path,
            source: RepoSource<'_>,
            repo_kind: GitRepoKind,
        ) -> Result<(), GitCloneError> {
            let err = |op, source| GitCloneError {
                op,
                path: path.to_owned(),
                source,
            };

            let mut git_cmd = Command::new("git");
            git_cmd.args::<_, &OsStr>(["clone".as_ref(), source.as_ref(), path.as_ref()]);
            match repo_kind {
                GitRepoKind::Normal => (),
                GitRepoKind::Bare => {
                    git_cmd.arg("--bare");
                }
            }

            let status = git_cmd
                .status()
                .map_err(|e| err("spawn command".into(), Some(anyhow::Error::new(e))))?;

            if let Some(err_msg) = cmd_failure_err(status) {
                Err(err(err_msg, None))
            } else {
                Ok(())
            }

            // TODO: Track HEAD branch against `origin`?
            // TODO: `git reset`?
        }

        fn open_repo(&self, options: OpenRepoOptions<'_>) -> Result<Self::Repo, OpenRepoError> {
            let exists = |path, kind| {
                self.exists(path, kind)
                    .map_err(anyhow::Error::new)
                    .and_then(|res| Ok(res?))
                    .map_err(|source| OpenRepoError {
                        path: path.to_owned(),
                        source,
                    })
            };
            match options {
                OpenRepoOptions::Bare {
                    repo_path,
                    work_tree_path,
                } => exists(repo_path, GitRepoKind::Bare).map(|()| GitCliRepo {
                    repo_path: repo_path.to_owned(),
                    work_tree_path: work_tree_path.to_owned(),
                }),
                OpenRepoOptions::Normal { work_tree_path } => {
                    exists(work_tree_path, GitRepoKind::Normal).map(|()| GitCliRepo {
                        repo_path: work_tree_path.join(".git"),
                        work_tree_path: work_tree_path.to_owned(),
                    })
                }
            }
        }
    }

    impl GitCliRepo {
        fn git_cmd() -> Command {
            Command::new("git")
        }

        fn config_set(&self, path: &str, value: Option<impl AsRef<OsStr>>) -> anyhow::Result<()> {
            let mut cmd = Self::git_cmd();
            cmd.args(["config", path]);
            if let Some(value) = value {
                // TODO: How to prevent something dumb like an option injection here?
                cmd.arg(value);
            } else {
                cmd.arg("--unset-all");
            }

            let exit_status = self
                .run_cmd(cmd, |mut cmd| cmd.status())
                .context("failed to spawn command")?;
            if !exit_status.success() {
                return Err(anyhow!("command did not exit successfully"));
            }
            Ok(())
        }
    }

    impl GitRepoTrait for GitCliRepo {
        type ListFilesIter = Box<dyn Iterator<Item = PathBuf>>;

        fn run_cmd<T>(&self, mut cmd: Command, f: impl FnOnce(Command) -> T) -> T {
            let Self {
                work_tree_path,
                repo_path,
            } = &self;
            prep_cmd(&mut cmd, work_tree_path, repo_path);
            f(cmd)
        }

        fn set_excludes_file(&mut self, path: Option<&Path>) -> Result<(), GitSetExcludeFileError> {
            Ok(self.config_set(EXCLUDES_FILE_CONFIG_PATH, path)?)
        }

        fn list_files(&self) -> Result<Self::ListFilesIter, GitListFilesError> {
            let mut cmd = Self::git_cmd();
            cmd.arg("ls-files").stderr(Stdio::inherit());
            (|| {
                let cwd = current_dir()?;

                set_current_dir(&self.work_tree_path)
                    .context("failed to change working directory to work tree")?;

                let Output {
                    status,
                    stdout,
                    stderr: _,
                } = self
                    .run_cmd(cmd, |mut cmd| cmd.output())
                    .context("failed to spawn file listing command")
                    .map_err(|source| GitListFilesError { source })?;
                ensure!(status.success(), "command did not exit with 0");

                let files = BufRead::lines(Cursor::new(stdout))
                    .map(|l| {
                        l.context("failed to read line from output")
                            .and_then(|l| canonicalize_path(Path::new(&l)))
                    })
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter();

                set_current_dir(&cwd)
                    .context("failed to switch back to original working directory path")
                    .unwrap(); // there's nothing sensible a client could do here, so get outta here

                Ok(files)
            })()
            .map(|i| -> Box<dyn Iterator<Item = PathBuf>> { Box::new(i) })
            .map_err(|source| GitListFilesError { source })
        }

        fn reset(&mut self) -> Result<(), GitResetError> {
            let mut cmd = Self::git_cmd();
            cmd.arg("reset");
            Ok(self
                .run_cmd(cmd, |mut cmd| cmd.status())
                .map_err(anyhow::Error::new)
                .and_then(cmd_failure_res)?)
        }

        fn restore(&mut self) -> Result<(), GitRestoreError> {
            let mut cmd = Self::git_cmd();
            cmd.arg("restore");
            Ok(self
                .run_cmd(cmd, |mut cmd| cmd.status())
                .map_err(anyhow::Error::new)
                .and_then(cmd_failure_res)?)
        }
    }
}
