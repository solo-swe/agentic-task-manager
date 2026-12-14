//! The aliases read from `~/.ssh/config`'s text: each class of `Host` line, and what is left out.

use super::*;

#[test]
fn each_host_lines_aliases_are_suggested_in_order_each_once() {
    let text = "\
# My machines
Host build-box
    HostName 10.0.0.4
    User me
host gpu-vm home-server
HOST=pi
Host = \"quoted\"
Host build-box
Match host other
  Host indented
";
    assert_eq!(
        ssh_config_hosts(text),
        [
            "build-box",
            "gpu-vm",
            "home-server",
            "pi",
            "quoted",
            "indented"
        ]
    );
}

#[test]
fn patterns_negations_and_what_isnt_a_host_are_left_out() {
    let text =
        "Host *\nHost *.lan dev-? !bastion -oProxy\nHost\nHostName box\nHosts x\n#Host commented\n";
    assert_eq!(ssh_config_hosts(text), Vec::<String>::new());
    assert_eq!(ssh_config_hosts(""), Vec::<String>::new());
}

#[test]
fn at_most_the_limit_is_suggested() {
    let text = (0..100)
        .map(|n| format!("Host h{n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let hosts = ssh_config_hosts(&text);
    assert_eq!(hosts.len(), MAX_SUGGESTIONS);
    assert_eq!(hosts[0], "h0");
}

#[test]
fn a_suggestion_reads_as_its_host_and_source() {
    let suggestion = MachineSuggestion {
        host: "build-box".into(),
        source: SuggestionSource::SshConfig,
    };
    assert_eq!(
        serde_json::to_value(&suggestion).unwrap(),
        serde_json::json!({"host": "build-box", "source": "ssh_config"})
    );
}
