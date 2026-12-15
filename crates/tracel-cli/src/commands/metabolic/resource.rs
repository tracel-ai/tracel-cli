use crate::console::Resource;

pub fn node(value: &str) -> Resource {
    Resource {
        codes: Vec::new(),
        name: format!("node '{value}'"),
        plural: "nodes",
        listed_by: ["metabolic", "nodes", "list"].map(String::from).into(),
        within: None,
    }
}

pub fn program(value: &str) -> Resource {
    Resource {
        codes: Vec::new(),
        name: format!("program '{value}'"),
        plural: "programs",
        listed_by: ["metabolic", "programs", "list"].map(String::from).into(),
        within: None,
    }
}

pub fn key(value: &str) -> Resource {
    Resource {
        codes: Vec::new(),
        name: format!("key '{value}'"),
        plural: "keys",
        listed_by: ["metabolic", "keys", "list"].map(String::from).into(),
        within: None,
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::test_support::parse;

    #[rstest]
    #[case::node(node("gpu-1"))]
    #[case::program(program("support"))]
    #[case::key(key("support-bot"))]
    fn given_a_resource_of_the_cluster_when_its_error_says_how_to_list_them_then_tracel_has_that_command(
        #[case] resource: Resource,
    ) {
        let listed = parse(&resource.list_command());

        assert!(listed.is_ok(), "{:?}", listed.err());
    }
}
