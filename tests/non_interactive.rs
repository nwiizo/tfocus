use std::{fs, process::Command};

#[test]
fn inventory_is_read_only_and_disambiguates_roots() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["prod", "dev", ".terraform", ".git"] {
        let path = dir.path().join(name);
        fs::create_dir(&path).unwrap();
        fs::write(
            path.join("main.tf"),
            "resource \"local_file\" \"notes\" {\n}\n",
        )
        .unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_tfocus"))
        .env_clear()
        .arg("--non-interactive")
        .arg("--path")
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    let stdout = String::from_utf8(output.stdout).unwrap().replace('\\', "/");
    assert_eq!(
        stdout,
        "dev/main.tf\tlocal_file.notes\nprod/main.tf\tlocal_file.notes\n"
    );
}

#[test]
fn non_interactive_cannot_apply() {
    let output = Command::new(env!("CARGO_BIN_EXE_tfocus"))
        .env_clear()
        .args(["--non-interactive", "--operation", "apply"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--operation"));
}

#[test]
fn inventory_only_lists_real_top_level_declarations() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("main.tf"),
        r#"/* an obsolete example
resource "local_file" "obsolete" {
}
*/
locals {
  example = <<EOF
module "sample" {
}
EOF
}
resource "local_file" "one" {}
resource "local_file" "two" { count = 2 }
module "current" { source = "./modules/current" }
"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_tfocus"))
        .env_clear()
        .args(["-n", "-p"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "main.tf\tlocal_file.one\nmain.tf\tlocal_file.two\nmain.tf\tmodule.current\n"
    );
}

#[test]
fn malformed_file_aborts_before_printing_a_partial_inventory() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("ok.tf"), "module \"ok\" {}\n").unwrap();
    fs::write(dir.path().join("bad.tf"), "module \"bad\" {\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_tfocus"))
        .env_clear()
        .args(["-n", "-p"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("bad.tf"));
}
