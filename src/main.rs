mod cli;
mod display;
mod error;
mod executor;
mod project;
mod selector;
mod types;

use clap::Parser;
use std::path::Path;

use crate::cli::Cli;
use crate::display::Display;
use crate::error::{Result, TfocusError};
use crate::project::TerraformProject;
use crate::selector::{SelectItem, Selector};
use crate::types::Target;

fn selection_items(project: &TerraformProject, root: &Path) -> Vec<SelectItem<Target>> {
    let relative = |file: &Path| {
        file.strip_prefix(root)
            .unwrap_or(file)
            .display()
            .to_string()
    };
    let mut items = Vec::new();
    for path in project.get_unique_files() {
        let search_text = relative(&path);
        items.push(SelectItem {
            display: format!("{:4} {:12} {search_text}", items.len() + 1, "[File]"),
            search_text,
            data: Target::File(path),
        });
    }
    for resource in project.get_all_resources() {
        let kind = if resource.is_module {
            "[Module]"
        } else {
            "[Resource]"
        };
        let search_text = format!(
            "{}  {}",
            relative(&resource.file_path),
            resource.full_name()
        );
        items.push(SelectItem {
            display: format!("{:4} {kind:12} {search_text}", items.len() + 1),
            search_text,
            data: Target::Declaration(resource),
        });
    }
    items
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let level = if cli.verbose { "debug" } else { "error" };
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(level)).init();

    // Parse the Terraform project
    let project = match TerraformProject::parse_directory(Path::new(&cli.path)) {
        Ok(project) => project,
        Err(TfocusError::NoTerraformFiles) => {
            eprintln!("Error: No Terraform files found in the current directory or its children.");
            eprintln!("Please run this command from a directory containing Terraform files.");
            std::process::exit(1);
        }
        Err(e) => return Err(e),
    };

    if cli.non_interactive {
        let mut rows = Vec::new();
        for resource in project.get_all_resources() {
            let file = resource
                .file_path
                .strip_prefix(&cli.path)
                .unwrap_or(&resource.file_path);
            rows.push(format!("{}\t{}", file.display(), resource.full_name()));
        }
        rows.sort();
        for row in rows {
            println!("{row}");
        }
        return Ok(());
    }

    let items = selection_items(&project, &cli.path);
    if items.is_empty() {
        println!("No resource or module declarations found.");
        return Ok(());
    }
    let Some(target) = Selector::new(items).run()? else {
        println!("\nOperation cancelled");
        return Ok(());
    };
    let resources = project.get_resources_by_target(&target);

    Display::print_header("\nSelected resources:");
    for resource in &resources {
        Display::print_resource(resource);
    }

    println!();
    // Execute the selected resources
    executor::execute_with_resources(&resources, cli.operation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_the_dev_module_cannot_include_the_prod_module() {
        let dir = tempfile::tempdir().unwrap();
        for root in ["dev", "prod"] {
            let path = dir.path().join(root);
            std::fs::create_dir(&path).unwrap();
            std::fs::write(path.join("main.tf"), "module \"app\" {}\n").unwrap();
        }
        let project = TerraformProject::parse_directory(dir.path()).unwrap();
        let items = selection_items(&project, dir.path());
        assert_eq!(items.len(), 4);
        let item = items
            .iter()
            .find(|item| {
                item.search_text.contains("dev") && item.search_text.contains("module.app")
            })
            .unwrap();
        let selected = project.get_resources_by_target(&item.data);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].file_path, dir.path().join("dev/main.tf"));
    }
}
