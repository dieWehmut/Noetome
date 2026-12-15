use super::*;

// Both pinned runs together have 454 candidates. Split claims are never
// eligible, so a valid list needs at most 454 three-digit IDs and 453 commas.
const MAX_MEMBERS: usize = 454;
const MAX_LIST_BYTES: usize = MAX_MEMBERS * 4 - 1;
const INVALID_PARALLEL: &str = "同段对读选择无效";

pub(super) fn parse(options: &[OsString]) -> Result<Vec<usize>> {
    if options.is_empty() {
        return Ok(Vec::new());
    }
    let [flag, value] = options else {
        return Err(INVALID_PARALLEL.into());
    };
    let value = value.to_str().ok_or(INVALID_PARALLEL)?;
    check(
        flag == "--parallel" && value.len() <= MAX_LIST_BYTES,
        INVALID_PARALLEL,
    )?;
    let ids = value
        .split(',')
        .map(|id| {
            check(
                !id.starts_with('0') && id.bytes().all(|b| b.is_ascii_digit()),
                INVALID_PARALLEL,
            )?;
            id.parse::<usize>().map_err(|_| INVALID_PARALLEL.into())
        })
        .collect::<Result<Vec<_>>>()?;
    validate_reading_ids(&ids)?;
    Ok(ids)
}

// Apply the same bound to desktop IPC and command-line selections before
// opening a job. Membership itself is checked on the verified projection.
pub fn validate_reading_ids(ids: &[usize]) -> Result<()> {
    let mut seen = BTreeSet::new();
    check(
        ids.len() <= MAX_MEMBERS
            && ids
                .iter()
                .all(|&id| (1..=MAX_MEMBERS).contains(&id) && seen.insert(id)),
        INVALID_PARALLEL,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(value: &str) -> Vec<OsString> {
        vec!["--parallel".into(), value.into()]
    }

    fn rejected(options: &[OsString]) -> String {
        parse(options).unwrap_err().to_string()
    }

    #[test]
    fn accepts_empty_and_valid_boundaries() {
        assert!(parse(&[]).unwrap().is_empty());
        assert_eq!(parse(&arguments("1")).unwrap(), vec![1]);
        assert_eq!(parse(&arguments("454")).unwrap(), vec![454]);
        assert_eq!(parse(&arguments("131,29,30")).unwrap(), vec![131, 29, 30]);
        let all = (1..=MAX_MEMBERS)
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            parse(&arguments(&all)).unwrap(),
            (1..=MAX_MEMBERS).collect::<Vec<_>>()
        );
    }

    #[test]
    fn rejects_invalid_argument_shapes_with_one_message() {
        for options in [
            vec![OsString::from("--parallel")],
            vec![
                OsString::from("--parallel"),
                OsString::from("1"),
                OsString::from("2"),
            ],
            vec![OsString::from("--other"), OsString::from("1")],
            vec![OsString::from("--parallel=1")],
            vec![OsString::from("1")],
        ] {
            assert_eq!(rejected(&options), INVALID_PARALLEL);
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let options = [OsString::from("--parallel"), OsString::from_vec(vec![0xff])];
            assert_eq!(rejected(&options), INVALID_PARALLEL);
        }
    }

    #[test]
    fn rejects_member_value_boundaries() {
        for value in [
            "", "0", "455", "01", "0001", "1,0", "1,455", "1,,2", ",1", "1,", "+1", "1, 2", "１",
            "1\n",
        ] {
            assert_eq!(rejected(&arguments(value)), INVALID_PARALLEL, "{value:?}");
        }
    }

    #[test]
    fn rejects_duplicate_members_without_echoing_input() {
        for value in ["29,30,29", "454,1,454", "1,1"] {
            let error = rejected(&arguments(value));
            assert_eq!(error, INVALID_PARALLEL);
            assert!(!error.contains(value));
        }
    }

    #[test]
    fn rejects_numeric_overflow_and_oversized_lists() {
        assert_eq!(rejected(&arguments(&"9".repeat(64))), INVALID_PARALLEL);
        assert_eq!(
            rejected(&arguments(&"9".repeat(MAX_LIST_BYTES))),
            INVALID_PARALLEL
        );
        let oversized = vec!["1"; 1000].join(",");
        assert!(oversized.len() > MAX_LIST_BYTES);
        assert_eq!(rejected(&arguments(&oversized)), INVALID_PARALLEL);
    }
}
