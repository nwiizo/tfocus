use log::{debug, error};
use std::env;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use crate::cli::Operation;
use crate::display::Display;
use crate::error::{Result, TfocusError};
use crate::selector::{SelectItem, Selector};
use crate::types::Resource;

/// Stores the child process ID for signal handling
static CHILD_PID: AtomicU32 = AtomicU32::new(0);

/// Main entry point for executing Terraform commands on selected resources
pub fn execute_with_resources(resources: &[Resource], operation: Option<Operation>) -> Result<()> {
    let working_dir = get_working_directory(resources)?;
    let target_options = create_target_options(resources)?;
    let operation = match operation {
        Some(operation) => operation,
        None => select_operation()?,
    };
    let running = setup_signal_handler()?;

    let result =
        execute_terraform_command(&operation, &target_options, working_dir, running.clone())?;

    // If plan was successful, suggest terraform apply with the same targets
    if result && matches!(operation, Operation::Plan) {
        Display::print_header("\nReview the targeted plan before applying changes.");
    }

    Ok(())
}

/// Sets up the Ctrl+C signal handler
fn setup_signal_handler() -> Result<Arc<AtomicBool>> {
    let running = Arc::new(AtomicBool::new(true));
    let r = running.clone();

    ctrlc::set_handler(move || {
        r.store(false, Ordering::SeqCst);
        #[cfg(unix)]
        {
            use nix::sys::signal::{self, Signal};
            use nix::unistd::Pid;
            let pid = CHILD_PID.load(Ordering::SeqCst);
            if pid != 0 {
                let _ = signal::kill(Pid::from_raw(pid as i32), Signal::SIGTERM);
            }
        }
    })
    .map_err(|e| TfocusError::CommandExecutionError(e.to_string()))?;

    Ok(running)
}

/// Creates target options for the Terraform command
fn create_target_options(resources: &[Resource]) -> Result<Vec<String>> {
    let target_options: Vec<String> = resources
        .iter()
        .map(|r| format!("-target={}", r.target_string()))
        .collect();

    if target_options.is_empty() {
        return Err(TfocusError::ParseError("No targets specified".to_string()));
    }

    Ok(target_options)
}

/// Prompts the user to select an operation (plan or apply)
fn select_operation() -> Result<Operation> {
    Display::print_header("Select operation:");

    let items = vec![
        SelectItem {
            display: "plan  - Show changes to be made".to_string(),
            search_text: "plan terraform show changes".to_string(),
            data: Operation::Plan,
        },
        SelectItem {
            display: "apply - Execute the planned changes".to_string(),
            search_text: "apply terraform execute changes".to_string(),
            data: Operation::Apply,
        },
    ];

    let mut selector = Selector::new(items);
    match selector.run()? {
        Some(operation) => Ok(operation),
        None => {
            println!("\nOperation cancelled");
            std::process::exit(0);
        }
    }
}

/// Terraform addresses are relative to one root module.
fn get_working_directory(resources: &[Resource]) -> Result<&Path> {
    let root = resources
        .first()
        .and_then(|r| r.file_path.parent())
        .ok_or_else(|| TfocusError::ParseError("No working directory".to_string()))?;
    if resources.iter().any(|r| r.file_path.parent() != Some(root)) {
        return Err(TfocusError::ParseError(
            "Selection spans multiple directories. Use --path to choose one root.".into(),
        ));
    }
    Ok(root)
}

/// Executes the Terraform command with the specified options
fn execute_terraform_command(
    operation: &Operation,
    target_options: &[String],
    working_dir: &Path,
    running: Arc<AtomicBool>,
) -> Result<bool> {
    // read `TERRAFORM_BINARY_NAME` env, fallback to "terraform"
    let terraform_binary =
        env::var("TERRAFORM_BINARY_NAME").unwrap_or_else(|_| "terraform".to_string());
    let mut command = Command::new(&terraform_binary);
    command.arg(operation.to_string()).current_dir(working_dir);

    command.args(target_options);

    let command_str = format!(
        "{} {} {}",
        terraform_binary,
        operation,
        target_options.join(" "),
    );
    println!("Working directory: {}", working_dir.display());
    Display::print_command(&command_str);
    debug!(
        "Executing terraform command in directory: {:?}",
        working_dir
    );
    debug!("Full command: {:?}", command);

    let mut child = command
        .spawn()
        .map_err(|e| TfocusError::CommandExecutionError(e.to_string()))?;

    CHILD_PID.store(child.id(), Ordering::SeqCst);
    let status = child.wait();
    CHILD_PID.store(0, Ordering::SeqCst);
    match status {
        Ok(status) if status.success() => {
            if running.load(Ordering::SeqCst) {
                debug!("Terraform command executed successfully");
                Display::print_success("Operation completed successfully");
                Ok(true)
            } else {
                Display::print_header("\nOperation cancelled by user");
                Ok(false)
            }
        }
        Ok(status) => {
            let error_msg = format!("Terraform command failed with status: {}", status);
            error!("{}", error_msg);
            Err(TfocusError::TerraformError(error_msg))
        }
        Err(e) => {
            let error_msg = format!("Failed to execute terraform command: {}", e);
            error!("{}", error_msg);
            Err(TfocusError::CommandExecutionError(error_msg))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_create_target_options() {
        let resources = vec![
            Resource {
                resource_type: "aws_instance".to_string(),
                name: "web".to_string(),
                is_module: false,
                file_path: PathBuf::from("main.tf"),
                has_count: false,
                has_for_each: false,
                index: None,
            },
            Resource {
                resource_type: "aws_instance".to_string(),
                name: "app".to_string(),
                is_module: false,
                file_path: PathBuf::from("main.tf"),
                has_count: true,
                has_for_each: false,
                index: Some("0".to_string()),
            },
        ];

        let options = create_target_options(&resources).unwrap();
        assert_eq!(options[0], "-target=aws_instance.web");
        assert_eq!(options[1], "-target=aws_instance.app[0]");
        let mut mixed = resources;
        mixed[0].file_path = PathBuf::from("dev/main.tf");
        mixed[1].file_path = PathBuf::from("prod/main.tf");
        assert!(get_working_directory(&mixed).is_err());
    }
}
