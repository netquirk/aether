use crate::common::{CodingWorkspace, McpClientExt, TestResult, call_tool_error};
use serde_json::{Value, json};
use std::path::Path;

#[tokio::test]
async fn existing_files_must_be_read_before_they_are_edited_or_overwritten() -> TestResult {
    let workspace = CodingWorkspace::new().await;
    // Independent paths: a blocked call now shows the content and marks the
    // file read, so a later call on the same path is no longer blind.
    let edit_path = workspace.write("test.txt", "original content");
    let write_path = workspace.write("other.txt", "original content");

    let edit_error = call_tool_error(&workspace.client, "edit_file", edit(&edit_path, "original", "edited")).await;
    let write_error = call_tool_error(&workspace.client, "write_file", write(&write_path, "written")).await;

    let edit_display = edit_path.display().to_string();
    let write_display = write_path.display().to_string();
    assert!(
        edit_error.contains(&format!("You must use read_file on '{edit_display}' before editing it")),
        "{edit_error}"
    );
    assert!(
        write_error.contains(&format!("File '{write_display}' already exists. You must use read_file")),
        "{write_error}"
    );
    assert!(edit_error.contains("original content"), "a blocked edit shows the content: {edit_error}");
    assert!(write_error.contains("original content"), "a blocked overwrite shows the content: {write_error}");
    // A blocked call must not modify the file.
    assert_eq!(workspace.read("test.txt")?, "original content");
    assert_eq!(workspace.read("other.txt")?, "original content");
    Ok(())
}

#[tokio::test]
async fn only_successfully_read_files_unlock_editing() -> TestResult {
    let workspace = CodingWorkspace::new().await;
    let read_path = workspace.write("read.txt", "content");
    let unread_path = workspace.write("unread.txt", "content");
    let late_path = workspace.path("late.txt");

    workspace.client.call("read_file", read(&read_path)).await?;
    call_tool_error(&workspace.client, "read_file", read(&late_path)).await;
    workspace.write("late.txt", "content");

    workspace.client.call("edit_file", edit(&read_path, "content", "edited")).await?;
    for path in [unread_path, late_path] {
        let error = call_tool_error(&workspace.client, "edit_file", edit(&path, "content", "edited")).await;
        assert!(error.contains("before editing it"), "{}: {error}", path.display());
    }
    assert_eq!(workspace.read("read.txt")?, "edited");
    assert_eq!(workspace.read("unread.txt")?, "content");
    Ok(())
}

#[tokio::test]
async fn files_the_agent_wrote_or_edited_can_be_changed_again_without_rereading() -> TestResult {
    let workspace = CodingWorkspace::new().await;
    let path = workspace.path("created.txt");

    workspace.client.call("write_file", write(&path, "one")).await?;
    workspace.client.call("edit_file", edit(&path, "one", "two")).await?;
    workspace.client.call("write_file", write(&path, "three")).await?;
    workspace.client.call("edit_file", edit(&path, "three", "four")).await?;

    assert_eq!(workspace.read("created.txt")?, "four");
    Ok(())
}

#[tokio::test]
async fn a_blocked_edit_returns_the_content_and_unlocks_the_retry() -> TestResult {
    let workspace = CodingWorkspace::new().await;
    let path = workspace.write("retry.txt", "original content");

    let error = call_tool_error(&workspace.client, "edit_file", edit(&path, "original", "edited")).await;
    assert!(error.contains("before editing it"), "{error}");
    assert!(error.contains("original content"), "the blocked edit must show the content: {error}");

    // The blocked call marked the file read and showed its content, so the
    // model's next identical edit is no longer a blind edit.
    workspace.client.call("edit_file", edit(&path, "original", "edited")).await?;
    assert_eq!(workspace.read("retry.txt")?, "edited content");
    Ok(())
}

#[tokio::test]
async fn a_blocked_overwrite_returns_the_content_and_unlocks_the_retry() -> TestResult {
    let workspace = CodingWorkspace::new().await;
    let path = workspace.write("overwrite.txt", "original content");

    let error = call_tool_error(&workspace.client, "write_file", write(&path, "written")).await;
    assert!(error.contains("before overwriting"), "{error}");
    assert!(error.contains("original content"), "the blocked overwrite must show the content: {error}");

    workspace.client.call("write_file", write(&path, "written")).await?;
    assert_eq!(workspace.read("overwrite.txt")?, "written");
    Ok(())
}

fn read(path: &Path) -> Value {
    json!({ "filePath": path })
}

fn edit(path: &Path, old: &str, new: &str) -> Value {
    json!({ "filePath": path, "edits": [{ "oldString": old, "newString": new }] })
}

fn write(path: &Path, content: &str) -> Value {
    json!({ "filePath": path, "content": content })
}
