use crate::error::{Error, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub(crate) fn folder(raw: &str) -> Result<String> {
    let path = match raw.split_once('/') {
        Some(("~", rest)) => home()?.join(rest.trim_start_matches('/')),
        _ if raw == "~" => home()?,
        _ => PathBuf::from(raw),
    };
    // Strip trailing separators and /., which would otherwise follow a final symlink.
    let path: PathBuf = path.components().collect();
    let meta = fs::symlink_metadata(&path)
        .map_err(|_| Error::invalid("Provide an existing, accessible folder."))?;
    if !meta.is_dir() {
        return Err(Error::invalid(
            "Select a folder, not a file or symbolic link.",
        ));
    }
    let resolved = path.canonicalize()?;
    if resolved == Path::new("/") {
        return Err(Error::invalid("The filesystem root cannot be changed."));
    }
    resolved
        .into_os_string()
        .into_string()
        .map_err(|_| Error::invalid("The folder path must be UTF-8."))
}

fn home() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| Error::invalid("HOME must be an absolute path."))
}

pub fn run(
    action: &str,
    raw: &str,
    mut call: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Value> {
    let read = |data: Value| -> Result<BTreeSet<String>> { Ok(serde_json::from_value(data)?) };
    let exclude = match action {
        "list" => return Ok(json!({"paths": read(call("search.list",json!({}))?)?})),
        "exclude" => true,
        "include" => false,
        _ => return Err(Error::invalid("Unknown search action.")),
    };
    let path = folder(raw)?;
    let mut expected = read(call("search.list", json!({}))?)?;
    let changed = if exclude {
        expected.insert(path.clone())
    } else {
        expected.remove(&path)
    };
    if changed {
        call("search.set", json!({"path":path,"excluded":exclude}))?;
        let actual = read(call("search.list", json!({}))?)?;
        if !expected.is_subset(&actual) || actual.contains(&path) != exclude {
            return Err(Error::new(
                "verification_failed",
                "Spotlight exclusions differed from the expected list. Check mac search list.",
            ));
        }
    }
    Ok(json!({"path":path,"excluded":exclude,"changed":changed}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("Örnek Folder");
        fs::create_dir(&dir).unwrap();
        let mut paths = BTreeSet::from(["/Other".to_owned()]);
        let mut writes = 0;
        let mut stub = |op: &str, a: Value| {
            if op == "search.set" {
                writes += 1;
                let p = a["path"].as_str().unwrap();
                if a["excluded"] == true {
                    paths.insert(p.to_owned());
                } else {
                    paths.remove(p);
                }
            }
            Ok(json!(paths))
        };
        for (action, changed) in [
            ("exclude", true),
            ("exclude", false),
            ("include", true),
            ("include", false),
        ] {
            let v = run(action, dir.to_str().unwrap(), &mut stub).unwrap();
            assert_eq!(v["changed"], changed);
            assert_eq!(v["path"], json!(dir.canonicalize().unwrap()));
        }
        assert_eq!(
            run("list", "", &mut stub).unwrap(),
            json!({"paths":["/Other"]})
        );
        assert_eq!(writes, 2);
    }
    #[test]
    fn search_invalid_paths_never_reach_the_store() {
        let d = tempfile::tempdir().unwrap();
        let link = d.path().join("link");
        std::os::unix::fs::symlink(d.path(), &link).unwrap();
        let file = d.path().join("file");
        fs::write(&file, "").unwrap();
        for p in [
            link.join("."),
            file,
            d.path().join("missing"),
            PathBuf::from("/"),
        ] {
            assert!(run("exclude", p.to_str().unwrap(), |_, _| panic!()).is_err());
        }
    }
    #[test]
    fn search_checks_target_and_unrelated_entries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap();
        for after in [json!([path]), json!(["/Other"])] {
            let mut responses = [json!(["/Other"]), Value::Null, after].into_iter();
            let err = run("exclude", path.to_str().unwrap(), |_, _| {
                Ok(responses.next().unwrap())
            })
            .unwrap_err();
            assert_eq!(err.code, "verification_failed");
        }
    }
}
