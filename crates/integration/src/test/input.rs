use std::collections::HashMap;
use std::time::Duration;

use settings::Setting as _;
use warp::features::FeatureFlag;
use warp::integration_testing::clipboard::write_to_clipboard;
use warp::integration_testing::input::{
    AutosuggestionState, assert_autosuggestion_state, input_contains_string, input_is_empty,
    latest_buffer_operations_are_empty, open_inline_model_selector_from_chip,
    tab_completions_menu_is_open, toggle_inline_model_selector_from_chip,
};
use warp::integration_testing::step::new_step_with_default_assertions;
use warp::integration_testing::terminal::util::{
    ExpectedExitStatus, current_shell_starter_and_version,
};
use warp::integration_testing::terminal::{
    assert_input_editor_contents, execute_command_for_single_terminal_in_tab,
    wait_until_bootstrapped_single_pane_for_tab,
};
use warp::integration_testing::view_getters::{
    single_input_view_for_tab, single_terminal_view_for_tab,
};
use warp::settings::AliasExpansionEnabled;
use warp::terminal::shell::ShellType;
use warpui_core::integration::{AssertionCallback, TestStep};
use warpui_core::{Event, async_assert_eq};

use super::new_builder;
use crate::Builder;
use crate::util::{ShellRcType, write_rc_files_for_test};

/// Ensures that tab completions are hidden when the completions menu is opened
/// but re-appear when the menu is closed.
pub fn test_autosuggestions_are_hidden_when_opening_tab_completions() -> Builder {
    FeatureFlag::RemoveAutosuggestionDuringTabCompletions.set_enabled(true);

    new_builder()
        // Ensure that $HOME contains a directory as a tab-completion candidate.
        .with_setup(|utils| {
            let dir = utils.test_dir();
            std::fs::create_dir(dir.join("foo")).expect("must be able to create dirs for test");
        })
        .with_step(wait_until_bootstrapped_single_pane_for_tab(0))
        // Execute a command so that we can generate autosuggestions.
        .with_step(execute_command_for_single_terminal_in_tab(
            0,
            "cd .".into(),
            ExpectedExitStatus::Success,
            (),
        ))
        .with_step(
            new_step_with_default_assertions("Insert 'cd' into input")
                .with_typed_characters(&["cd "])
                .add_named_assertion(
                    "Ensure cd is in input",
                    input_contains_string(0, String::from("cd ")),
                )
                .add_named_assertion(
                    "Ensure autosuggestion is present",
                    assert_autosuggestion_state(
                        0,
                        AutosuggestionState::ActiveWithText(String::from(".")),
                    ),
                ),
        )
        .with_step(
            new_step_with_default_assertions("Open tab completions menu")
                .with_keystrokes(&["tab"])
                .add_named_assertion(
                    "Ensure tab completions menu is open",
                    tab_completions_menu_is_open(0, true),
                )
                .add_named_assertion(
                    "Ensure autosuggestion is closed",
                    assert_autosuggestion_state(0, AutosuggestionState::Closed),
                ),
        )
        .with_step(
            new_step_with_default_assertions("Close tab completions menu")
                .with_keystrokes(&["escape"])
                .add_named_assertion(
                    "Ensure tab completions menu is closed",
                    tab_completions_menu_is_open(0, false),
                )
                .add_named_assertion(
                    "Ensure autosuggestion is closed",
                    assert_autosuggestion_state(
                        0,
                        AutosuggestionState::ActiveWithText(String::from(".")),
                    ),
                ),
        )
}

pub fn test_inline_model_selector_restores_prompt_on_dismissal() -> Builder {
    FeatureFlag::RestorePromptOnInlineModelSelectorSearch.set_enabled(true);

    let original_prompt = "explain this tricky rust lifetime";
    new_builder()
        .with_step(wait_until_bootstrapped_single_pane_for_tab(0))
        .with_step(
            new_step_with_default_assertions("Type prompt before opening model selector")
                .with_typed_characters(&[original_prompt])
                .add_named_assertion(
                    "Prompt is present before opening selector",
                    input_contains_string(0, original_prompt.to_owned()),
                ),
        )
        .with_step(open_inline_model_selector_from_chip())
        .with_step(
            new_step_with_default_assertions("Type model search")
                .with_typed_characters(&["claude"])
                .add_named_assertion(
                    "Model search text is in the input",
                    input_contains_string(0, "claude".to_owned()),
                ),
        )
        .with_step(
            new_step_with_default_assertions("Dismiss model selector")
                .with_keystrokes(&["escape"])
                .add_named_assertion(
                    "Original prompt is restored after dismissal",
                    input_contains_string(0, original_prompt.to_owned()),
                ),
        )
}

pub fn test_inline_model_selector_restores_prompt_on_model_selection() -> Builder {
    FeatureFlag::RestorePromptOnInlineModelSelectorSearch.set_enabled(true);

    let original_prompt = "summarize this output without losing details";
    new_builder()
        .with_step(wait_until_bootstrapped_single_pane_for_tab(0))
        .with_step(
            new_step_with_default_assertions("Type prompt before opening model selector")
                .with_typed_characters(&[original_prompt])
                .add_named_assertion(
                    "Prompt is present before opening selector",
                    input_contains_string(0, original_prompt.to_owned()),
                ),
        )
        .with_step(open_inline_model_selector_from_chip())
        .with_step(
            new_step_with_default_assertions("Type model search")
                .with_typed_characters(&["auto"])
                .add_named_assertion(
                    "Model search text is in the input",
                    input_contains_string(0, "auto".to_owned()),
                ),
        )
        .with_step(
            new_step_with_default_assertions("Select highlighted model")
                .with_keystrokes(&["enter"])
                .add_named_assertion(
                    "Original prompt is restored after model selection",
                    input_contains_string(0, original_prompt.to_owned()),
                ),
        )
}

pub fn test_inline_model_selector_restores_prompt_on_chip_toggle_close() -> Builder {
    FeatureFlag::RestorePromptOnInlineModelSelectorSearch.set_enabled(true);

    let original_prompt = "refactor this into smaller modules";
    new_builder()
        .with_step(wait_until_bootstrapped_single_pane_for_tab(0))
        .with_step(
            new_step_with_default_assertions("Type prompt before opening model selector")
                .with_typed_characters(&[original_prompt])
                .add_named_assertion(
                    "Prompt is present before opening selector",
                    input_contains_string(0, original_prompt.to_owned()),
                ),
        )
        .with_step(open_inline_model_selector_from_chip())
        .with_step(
            new_step_with_default_assertions("Type model search")
                .with_typed_characters(&["claude"])
                .add_named_assertion(
                    "Model search text is in the input",
                    input_contains_string(0, "claude".to_owned()),
                ),
        )
        .with_step(
            toggle_inline_model_selector_from_chip().add_named_assertion(
                "Original prompt is restored after toggling closed",
                input_contains_string(0, original_prompt.to_owned()),
            ),
        )
}

pub fn test_latest_buffer_operations() -> Builder {
    new_builder()
        .with_step(wait_until_bootstrapped_single_pane_for_tab(0))
        // Execute a command so that we can generate autosuggestions.
        .with_step(execute_command_for_single_terminal_in_tab(
            0,
            "cd .".into(),
            ExpectedExitStatus::Success,
            (),
        ))
        .with_step(
            new_step_with_default_assertions("Check initial state").add_named_assertion(
                "Ensure the latest buffer operations start off empty",
                latest_buffer_operations_are_empty(0, true),
            ),
        )
        .with_step(
            new_step_with_default_assertions("Write into the input")
                .with_typed_characters(&["echo 'foo'"])
                .add_named_assertion(
                    "Ensure the input was written to",
                    input_contains_string(0, String::from("echo 'foo'")),
                )
                .add_named_assertion(
                    "Ensure the latest buffer operations are non-empty",
                    latest_buffer_operations_are_empty(0, false),
                ),
        )
        .with_step(
            new_step_with_default_assertions("Run the command with the current buffer text")
                .with_keystrokes(&["enter"])
                .add_named_assertion("Ensure the input is empty", input_is_empty(0))
                .add_named_assertion(
                    "Ensure the latest buffer operations are empty",
                    latest_buffer_operations_are_empty(0, true),
                ),
        )
}

pub fn test_ctrl_y_yanks_killed_input() -> Builder {
    let sentinel = "echo ctrl-y-yank-sentinel";
    new_builder()
        .with_step(wait_until_bootstrapped_single_pane_for_tab(0))
        .with_step(
            new_step_with_default_assertions("Check the input starts empty").add_named_assertion(
                "Input is empty after bootstrap",
                assert_input_editor_contents(0, ""),
            ),
        )
        .with_step(
            new_step_with_default_assertions("Type the sentinel into the input")
                .with_typed_characters(&[sentinel])
                .add_named_assertion(
                    "Input contains exactly the sentinel",
                    assert_input_editor_contents(0, sentinel),
                ),
        )
        .with_step(
            new_step_with_default_assertions("Kill the input with ctrl-u")
                .with_keystrokes(&["ctrl-u"])
                .add_named_assertion(
                    "Input is empty after ctrl-u",
                    assert_input_editor_contents(0, ""),
                ),
        )
        .with_step(
            new_step_with_default_assertions("Yank the killed input with ctrl-y")
                .with_keystrokes(&["ctrl-y"])
                .add_named_assertion(
                    "Input contains exactly the killed sentinel after ctrl-y",
                    assert_input_editor_contents(0, sentinel),
                ),
        )
}

pub fn test_middle_click_paste() -> Builder {
    new_builder()
        .with_step(wait_until_bootstrapped_single_pane_for_tab(0))
        .with_step(write_to_clipboard(String::from("abc")).add_named_assertion(
            "Ensure the input is empty to start",
            input_contains_string(0, String::from("")),
        ))
        .with_step(
            TestStep::new("Middle click in the input editor")
                .with_event_fn(|app, window_id| {
                    let input_view = single_input_view_for_tab(app, window_id, 0);
                    input_view.update(app, |view, ctx| {
                        let mut position = ctx
                            .element_position_by_id(view.prompt_save_position_id())
                            .expect("prompt should have a position")
                            .origin();
                        // Move the position slightly so it's clearly over the editor.
                        position.set_x(position.x() + 10.);
                        position.set_y(position.y() + 5.);
                        Event::MiddleMouseDown {
                            position,
                            cmd: false,
                            shift: false,
                            click_count: 1,
                        }
                    })
                })
                .add_named_assertion(
                    "Ensure the text is pasted once",
                    input_contains_string(0, String::from("abc")),
                ),
        )
        .with_step(
            TestStep::new("Middle click on the prompt area")
                .with_event_fn(|app, window_id| {
                    let input_view = single_input_view_for_tab(app, window_id, 0);
                    input_view.update(app, |view, ctx| {
                        let mut position = ctx
                            .element_position_by_id(view.prompt_save_position_id())
                            .expect("prompt should have a position")
                            .origin();
                        // Move the position slightly so it's clearly over the prompt.
                        position.set_x(position.x() + 10.);
                        position.set_y(position.y() + 5.);
                        Event::MiddleMouseDown {
                            position,
                            cmd: false,
                            shift: false,
                            click_count: 1,
                        }
                    })
                })
                .add_named_assertion(
                    "Ensure the text is pasted again",
                    input_contains_string(0, String::from("abcabc")),
                ),
        )
}

/// Checks that the git branch prompt chip value is correctly populated.
pub fn test_git_prompt_chips() -> Builder {
    // Note that we can't use the OUT_DIR for the temp directory
    // here because that would put us in the warp repo. We need to
    // be in a place in the filesystem that's not already a git repo.
    new_builder()
        .set_should_run_test(|| {
            // TODO(alokedesai): Re-enable for Powershell once the cause of the flakiness has been
            // resolved.
            let (starter, _) = current_shell_starter_and_version();
            starter.shell_type() != ShellType::PowerShell
        })
        .use_tmp_filesystem_for_test_root_directory()
        .with_step(wait_until_bootstrapped_single_pane_for_tab(0))
        .with_step(execute_command_for_single_terminal_in_tab(
            0,
            "git init -b main; git config user.email \"test@test.com\"; git config user.name \"Git TestUser\"".into(),
            ExpectedExitStatus::Success,
            (),
        ))
        .with_step(execute_command_for_single_terminal_in_tab(
            0,
            "touch file".into(),
            ExpectedExitStatus::Success,
            (),
        ))
        .with_step(
            new_step_with_default_assertions("Git branch chip should be populated").set_timeout(Duration::from_secs(15)).add_assertion(|app, window_id| {
                    let terminal_view = single_terminal_view_for_tab(app, window_id, 0);
                    terminal_view.read(app, |terminal_view, ctx| {
                        terminal_view.input().read(ctx, |input_view, ctx| {
                            let git_branch = input_view.prompt_render_helper.git_branch(ctx);
                            async_assert_eq!(git_branch, Some("main".to_string()))
                        })
                    })
            }),
        )
}

/// Boots a zsh session with alias expansion enabled and `alias_definition` in
/// `.zshrc`, then waits until the session reports `alias_name` with
/// `alias_value` so that later steps exercise expansion rather than a race
/// with bootstrap.
fn alias_expansion_builder(
    alias_definition: &'static str,
    alias_name: &'static str,
    alias_value: &'static str,
) -> Builder {
    new_builder()
        .set_should_run_test(|| {
            let (starter, _) = current_shell_starter_and_version();
            starter.shell_type() == ShellType::Zsh
        })
        .with_user_defaults(HashMap::from([(
            AliasExpansionEnabled::storage_key().to_owned(),
            true.to_string(),
        )]))
        .with_setup(move |utils| {
            write_rc_files_for_test(utils.test_dir(), alias_definition, [ShellRcType::Zsh]);
        })
        .with_step(wait_until_bootstrapped_single_pane_for_tab(0))
        .with_step(
            new_step_with_default_assertions("Wait for the shell to report the alias")
                .add_named_assertion(
                    "session knows the alias from .zshrc",
                    session_alias_value_is(0, alias_name, alias_value),
                ),
        )
}

fn session_alias_value_is(
    tab_idx: usize,
    alias_name: &'static str,
    expected_value: &'static str,
) -> AssertionCallback {
    Box::new(move |app, window_id| {
        let input = single_input_view_for_tab(app, window_id, tab_idx);
        input.read(app, |view, ctx| {
            let actual_value = view
                .active_session(ctx)
                .and_then(|session| session.alias_value(alias_name).map(str::to_owned));
            async_assert_eq!(
                actual_value.as_deref(),
                Some(expected_value),
                "session should report alias {alias_name:?} as {expected_value:?}"
            )
        })
    })
}

/// Regression test for warpdotdev/warp#7254: oh-my-zsh defines
/// `alias -- -='cd -'`, and typing `-` then Space must not rewrite the input to
/// `cd - `, because `-` is also how users start typing flags and options.
pub fn test_alias_expansion_does_not_expand_dash_alias_on_space() -> Builder {
    alias_expansion_builder("alias -- -='cd -'\n", "-", "cd -").with_step(
        new_step_with_default_assertions("Type '-' then Space into the empty input")
            .with_typed_characters(&["-", " "])
            .add_named_assertion(
                "input is exactly '- ' (the '-' alias was not expanded)",
                input_contains_string(0, String::from("- ")),
            ),
    )
}

/// `..` aliased to `cd ..` still expands when followed by Space, so skipping
/// dash-prefixed alias names does not affect directory-navigation shortcuts.
pub fn test_alias_expansion_expands_dot_dot_alias_on_space() -> Builder {
    alias_expansion_builder("alias ..='cd ..'\n", "..", "cd ..").with_step(
        new_step_with_default_assertions("Type '..' then Space into the empty input")
            .with_typed_characters(&["..", " "])
            .add_named_assertion(
                "input is 'cd .. ' (the '..' alias was expanded)",
                input_contains_string(0, String::from("cd .. ")),
            ),
    )
}
