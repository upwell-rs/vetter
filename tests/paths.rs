//! Error paths through nested fields, sequences and maps, rendered through `Display`.

#![cfg(feature = "derive")]

use std::collections::{BTreeMap, HashMap};

use vetter::{ErrorKind, Segment, Validate, ValidateExt};

/// A listener inside a cluster.
#[derive(Validate)]
struct Listener {
    #[validate(range(min = 1, max = 65535))]
    port: u16,
    #[validate(length(min = 1))]
    name: String,
}

/// Servers by name, and an ordered list of items.
#[derive(Validate)]
struct Cluster {
    #[validate(nested)]
    servers: BTreeMap<String, Listener>,
    #[validate(nested)]
    items: Vec<Listener>,
    #[validate(nested)]
    by_port: HashMap<u16, Listener>,
    #[validate(nested)]
    groups: Vec<BTreeMap<&'static str, Option<Box<Listener>>>>,
}

/// Wraps the cluster once more, so paths nest three levels deep.
#[derive(Validate)]
struct Deployment {
    #[validate(nested)]
    cluster: Cluster,
}

fn listener(port: u16, name: &str) -> Listener {
    Listener {
        port,
        name: name.to_owned(),
    }
}

fn empty_cluster() -> Cluster {
    Cluster {
        servers: BTreeMap::new(),
        items: Vec::new(),
        by_port: HashMap::new(),
        groups: Vec::new(),
    }
}

#[test]
fn map_keys_render_as_dotted_segments() {
    let cluster = Cluster {
        servers: BTreeMap::from([
            ("api".to_owned(), listener(80, "api")),
            ("web".to_owned(), listener(0, "web")),
        ]),
        ..empty_cluster()
    };

    let error = cluster.validate().expect_err("web port is 0");

    assert_eq!(error.path().to_string(), "servers.web.port");
    assert_eq!(
        error.path().segments().cloned().collect::<Vec<_>>(),
        [
            Segment::Field("servers"),
            Segment::Key("web".into()),
            Segment::Field("port"),
        ]
    );
}

#[test]
fn sequence_indexes_render_in_brackets() {
    let mut items: Vec<Listener> = (0..5).map(|n| listener(8000 + n, "ok")).collect();

    items[3].name.clear();

    let cluster = Cluster {
        items,
        ..empty_cluster()
    };

    assert_eq!(
        cluster.validate().expect_err("item 3").path().to_string(),
        "items[3].name"
    );
}

#[test]
fn integer_keys_and_deep_wrappers_build_the_full_path() {
    let cluster = Cluster {
        by_port: HashMap::from([(8080, listener(8080, ""))]),
        groups: vec![
            BTreeMap::new(),
            BTreeMap::from([("db", None), ("cache", Some(Box::new(listener(0, "c"))))]),
        ],
        ..empty_cluster()
    };
    let deployment = Deployment { cluster };

    let errors = deployment.validate_all().expect_err("two failures");
    let paths: Vec<String> = errors.iter().map(|e| e.path().to_string()).collect();

    assert_eq!(
        paths,
        [
            "cluster.by_port[\"8080\"].name",
            "cluster.groups[1].cache.port"
        ]
    );
    assert!(
        errors
            .iter()
            .all(|error| error.kind() != ErrorKind::Unavailable)
    );
}

#[test]
fn collecting_reports_every_element() {
    let cluster = Cluster {
        items: vec![listener(0, ""), listener(1, "ok"), listener(0, "x")],
        ..empty_cluster()
    };

    let errors = cluster.validate_all().expect_err("three failures");
    let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();

    assert_eq!(
        lines,
        [
            "items[0].port: value out of range (between 1 and 65535)",
            "items[0].name: length out of bounds (at least 1)",
            "items[2].port: value out of range (between 1 and 65535)",
        ]
    );
}
