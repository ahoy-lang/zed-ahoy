use std::{fs, path::Path};
use zed::{LanguageServerId, Worktree};
use zed_extension_api::{
    self as zed,
    serde_json::{self, json},
    settings::LspSettings,
    BuildTaskDefinition, BuildTaskDefinitionTemplatePayload, DebugConfig, DebugRequest,
    DebugScenario, LaunchRequest, Result, StartDebuggingRequestArgumentsRequest, TaskTemplate,
};

const DEBUG_LOCATOR: &str = "ahoy";
const SUPPORTED_ADAPTERS: [&str; 2] = ["CodeLLDB", "GDB"];

struct AhoyExtension {
    cached_binary_path: Option<String>,
}

/// Find the `.ahoy` source file a task was spawned for.
fn source_arg(args: &[String]) -> Option<&str> {
    args.iter()
        .find(|arg| arg.ends_with(".ahoy") || arg.as_str() == "$ZED_FILE")
        .map(String::as_str)
}

/// The compiler names the executable after the source file unless `-o` says
/// otherwise, and writes it into `output/` unless `-output-dir` says otherwise.
fn option_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn stem_of(path: &str) -> String {
    if path == "$ZED_FILE" {
        // Zed substitutes this in the launch configuration if the build task
        // we received still has unsubstituted task variables.
        return "$ZED_STEM".to_string();
    }
    Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("main")
        .to_string()
}

fn env_object(envs: Vec<(String, String)>) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for (key, value) in envs {
        map.insert(key, serde_json::Value::String(value));
    }
    serde_json::Value::Object(map)
}

impl AhoyExtension {
    fn debug_logging_enabled(
        &self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> bool {
        let Ok(settings) = LspSettings::for_worktree(language_server_id.as_ref(), worktree) else {
            return false;
        };

        let debug_value = |value: &Option<serde_json::Value>| {
            value
                .as_ref()
                .and_then(|value| value.get("debug"))
                .and_then(|debug| debug.as_bool())
                .unwrap_or(false)
        };

        debug_value(&settings.settings) || debug_value(&settings.initialization_options)
    }

    fn language_server_binary_path(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<String> {
        let language_server = language_server_id.as_ref();

        // Check if user has configured a custom binary path in settings
        if let Some(path) = LspSettings::for_worktree(language_server, worktree)
            .ok()
            .and_then(|settings| settings.binary)
            .and_then(|binary| binary.path)
        {
            return Ok(path);
        }

        // Try to find ahoy-lsp in PATH using Zed's which() helper
        if let Some(path) = worktree.which("ahoy-lsp") {
            return Ok(path);
        }

        // Check if we have a cached path that still exists
        if let Some(path) = &self.cached_binary_path {
            if fs::metadata(path).map_or(false, |stat| stat.is_file()) {
                return Ok(path.to_string());
            }
        }

        // Try common installation locations manually
        let home = std::env::var("HOME").unwrap_or_default();
        let possible_paths = vec![
            format!("{home}/.local/bin/ahoy-lsp"),
            "/usr/local/bin/ahoy-lsp".to_string(),
            "/usr/bin/ahoy-lsp".to_string(),
        ];

        for path in possible_paths {
            if fs::metadata(&path).map_or(false, |stat| stat.is_file()) {
                self.cached_binary_path = Some(path.clone());
                return Ok(path);
            }
        }

        Err("ahoy-lsp not found. Please install it and ensure it's in your PATH, or configure the binary path in settings.".into())
    }
}

impl zed::Extension for AhoyExtension {
    fn new() -> Self {
        Self {
            cached_binary_path: None,
        }
    }

    fn language_server_workspace_configuration(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<serde_json::Value>> {
        let settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree)
            .ok()
            .and_then(|lsp_settings| lsp_settings.settings.clone())
            .unwrap_or_default();
        Ok(Some(settings))
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<zed::Command> {
        let ahoy_lsp_binary_path =
            self.language_server_binary_path(language_server_id, worktree)?;

        // Debug logging writes per-symbol lines to stderr and is opt-in. The
        // server discards them unless AHOY_LSP_DEBUG is set.
        let mut env = Vec::new();
        if self.debug_logging_enabled(language_server_id, worktree) {
            env.push(("AHOY_LSP_DEBUG".to_string(), "1".to_string()));
        }

        Ok(zed::Command {
            command: ahoy_lsp_binary_path,
            args: vec![],
            env: env.into_iter().collect(),
        })
    }

    fn language_server_initialization_options(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Option<serde_json::Value>> {
        let settings = LspSettings::for_worktree(language_server_id.as_ref(), worktree)
            .ok()
            .and_then(|lsp_settings| lsp_settings.initialization_options.clone());
        Ok(settings)
    }

    // Debugging uses Zed's built-in native adapters; Ahoy compiles to C with
    // `-debug-info`, which emits DWARF line tables pointing at the `.ahoy`
    // source, so breakpoints in Ahoy buffers resolve to real instructions.
    fn dap_request_kind(
        &mut self,
        adapter_name: String,
        config: serde_json::Value,
    ) -> Result<StartDebuggingRequestArgumentsRequest, String> {
        if !SUPPORTED_ADAPTERS.contains(&adapter_name.as_str()) {
            return Err(format!("unsupported debug adapter: {adapter_name}"));
        }
        match config.get("request").and_then(|value| value.as_str()) {
            Some("attach") => Ok(StartDebuggingRequestArgumentsRequest::Attach),
            Some("launch") | None => Ok(StartDebuggingRequestArgumentsRequest::Launch),
            Some(other) => Err(format!("unsupported debug request: {other}")),
        }
    }

    fn dap_config_to_scenario(&mut self, config: DebugConfig) -> Result<DebugScenario, String> {
        if !SUPPORTED_ADAPTERS.contains(&config.adapter.as_str()) {
            return Err(format!("unsupported debug adapter: {}", config.adapter));
        }
        let mut configuration = match config.request {
            DebugRequest::Launch(launch) => json!({
                "request": "launch",
                "program": launch.program,
                "cwd": launch.cwd.unwrap_or_else(|| "$ZED_WORKTREE_ROOT".to_string()),
                "args": launch.args,
                "env": env_object(launch.envs),
            }),
            DebugRequest::Attach(attach) => json!({
                "request": "attach",
                "processId": attach.process_id,
            }),
        };
        if config.adapter == "CodeLLDB" {
            // Ahoy compiles to C, and the executable also contains the
            // generated runtime and libc. Without these LLDB settings,
            // "step into" walks those instead of the Ahoy source.
            configuration["sourceLanguages"] = json!(["c"]);
            configuration["initCommands"] = json!([
                "settings set target.process.thread.step-avoid-regexp '^ahoy_|^__GI_|^__libc_|^malloc$|^free$|^printf$|^srand$|^time$'",
                "settings set target.process.thread.step-avoid-libraries libc:libm:libpthread:libdl:ld-linux"
            ]);
        }
        Ok(DebugScenario {
            label: config.label,
            adapter: config.adapter,
            build: None,
            config: configuration.to_string(),
            tcp_connection: None,
        })
    }

    fn dap_locator_create_scenario(
        &mut self,
        locator_name: String,
        build_task: TaskTemplate,
        _resolved_label: String,
        debug_adapter_name: String,
    ) -> Option<DebugScenario> {
        if locator_name != DEBUG_LOCATOR
            || !SUPPORTED_ADAPTERS.contains(&debug_adapter_name.as_str())
        {
            return None;
        }
        let source = source_arg(&build_task.args)?;
        if !build_task.command.ends_with("ahoy-bin") {
            return None;
        }
        let stem = stem_of(source);

        // Reuse the user's Run File task but add the debug build flags. The
        // compiler currently builds the executable only when `-r` is present,
        // so the build step runs the program once before the debug session.
        let mut template = build_task;
        if !template.args.iter().any(|arg| arg == "-debug-info") {
            let insert_at = template
                .args
                .iter()
                .position(|arg| arg == "-r")
                .unwrap_or(template.args.len());
            template.args.insert(insert_at, "-debug-info".to_string());
        }
        if !template.args.iter().any(|arg| arg == "-r") {
            template.args.push("-r".to_string());
        }
        template.label = format!("Build {stem} (debug info)");

        Some(DebugScenario {
            label: format!("Debug {stem}"),
            adapter: debug_adapter_name,
            build: Some(BuildTaskDefinition::Template(
                BuildTaskDefinitionTemplatePayload {
                    locator_name: Some(DEBUG_LOCATOR.to_string()),
                    template,
                },
            )),
            config: "{}".to_string(),
            tcp_connection: None,
        })
    }

    fn run_dap_locator(
        &mut self,
        locator_name: String,
        build_task: TaskTemplate,
    ) -> Result<DebugRequest, String> {
        if locator_name != DEBUG_LOCATOR {
            return Err(format!("unknown debug locator: {locator_name}"));
        }
        let source = source_arg(&build_task.args)
            .ok_or("Ahoy debug task has no .ahoy source file")?
            .to_string();
        let stem = option_value(&build_task.args, "-o")
            .map(str::to_string)
            .unwrap_or_else(|| stem_of(&source));
        let output_dir = option_value(&build_task.args, "-output-dir")
            .map(str::to_string)
            .unwrap_or_else(|| "output".to_string());
        let cwd = build_task
            .cwd
            .clone()
            .ok_or("Ahoy debug task has no working directory")?;
        let program = if Path::new(&output_dir).is_absolute() {
            format!("{output_dir}/{stem}")
        } else {
            format!("{}/{output_dir}/{stem}", cwd.trim_end_matches('/'))
        };
        Ok(DebugRequest::Launch(LaunchRequest {
            program,
            cwd: Some(cwd),
            args: Vec::new(),
            envs: Vec::new(),
        }))
    }
}

zed::register_extension!(AhoyExtension);

#[cfg(test)]
mod tests {
    use super::*;
    use zed::Extension;

    fn run_file_task() -> TaskTemplate {
        TaskTemplate {
            label: "Run File".to_string(),
            command: "ahoy-bin".to_string(),
            args: vec![
                "-f".to_string(),
                "/work/src/game.ahoy".to_string(),
                "-r".to_string(),
            ],
            env: Vec::new(),
            cwd: Some("/work".to_string()),
        }
    }

    #[test]
    fn finds_source_and_output_overrides() {
        let args = vec![
            "-f".to_string(),
            "/work/src/game.ahoy".to_string(),
            "-o".to_string(),
            "custom".to_string(),
            "-output-dir".to_string(),
            "build".to_string(),
        ];
        assert_eq!(source_arg(&args), Some("/work/src/game.ahoy"));
        assert_eq!(option_value(&args, "-o"), Some("custom"));
        assert_eq!(option_value(&args, "-output-dir"), Some("build"));
        assert_eq!(stem_of("/work/src/game.ahoy"), "game");
    }

    #[test]
    fn locator_turns_run_task_into_debug_build() {
        let mut ext = AhoyExtension::new();
        let scenario = ext
            .dap_locator_create_scenario(
                "ahoy".to_string(),
                run_file_task(),
                "Run File".to_string(),
                "GDB".to_string(),
            )
            .expect("GDB should get a scenario");
        assert_eq!(scenario.adapter, "GDB");
        assert_eq!(scenario.config, "{}");
        let Some(BuildTaskDefinition::Template(payload)) = scenario.build else {
            panic!("expected a template build task");
        };
        assert_eq!(payload.locator_name.as_deref(), Some("ahoy"));
        assert!(payload.template.args.iter().any(|arg| arg == "-debug-info"));
        assert!(payload.template.args.iter().any(|arg| arg == "-r"));
    }

    #[test]
    fn locator_ignores_other_tasks_and_adapters() {
        let mut ext = AhoyExtension::new();
        assert!(ext
            .dap_locator_create_scenario(
                "ahoy".to_string(),
                run_file_task(),
                "Run File".to_string(),
                "Debugpy".to_string(),
            )
            .is_none());
        let mut task = run_file_task();
        task.command = "cargo".to_string();
        assert!(ext
            .dap_locator_create_scenario(
                "ahoy".to_string(),
                task,
                "Run File".to_string(),
                "CodeLLDB".to_string(),
            )
            .is_none());
    }

    #[test]
    fn locator_resolves_executable_path() {
        let mut ext = AhoyExtension::new();
        let request = ext
            .run_dap_locator("ahoy".to_string(), run_file_task())
            .unwrap();
        let DebugRequest::Launch(launch) = request else {
            panic!("expected a launch request");
        };
        assert_eq!(launch.program, "/work/output/game");
        assert_eq!(launch.cwd.as_deref(), Some("/work"));
    }

    #[test]
    fn locator_honours_output_overrides() {
        let mut task = run_file_task();
        task.args.extend([
            "-o".to_string(),
            "custom".to_string(),
            "-output-dir".to_string(),
            "build".to_string(),
        ]);
        let mut ext = AhoyExtension::new();
        let request = ext.run_dap_locator("ahoy".to_string(), task).unwrap();
        let DebugRequest::Launch(launch) = request else {
            panic!("expected a launch request");
        };
        assert_eq!(launch.program, "/work/build/custom");
    }

    #[test]
    fn generic_config_becomes_adapter_config() {
        let mut ext = AhoyExtension::new();
        let scenario = ext
            .dap_config_to_scenario(DebugConfig {
                label: "Debug game".to_string(),
                adapter: "CodeLLDB".to_string(),
                request: DebugRequest::Launch(LaunchRequest {
                    program: "/work/output/game".to_string(),
                    cwd: Some("/work".to_string()),
                    args: vec!["--verbose".to_string()],
                    envs: vec![("MODE".to_string(), "test".to_string())],
                }),
                stop_on_entry: None,
            })
            .unwrap();
        let config: serde_json::Value = serde_json::from_str(&scenario.config).unwrap();
        assert_eq!(config["request"], "launch");
        assert_eq!(config["program"], "/work/output/game");
        assert_eq!(config["args"][0], "--verbose");
        assert_eq!(config["env"]["MODE"], "test");
        assert_eq!(config["sourceLanguages"][0], "c");
        assert!(config["initCommands"][0]
            .as_str()
            .unwrap()
            .contains("step-avoid-regexp"));
    }

    #[test]
    fn gdb_config_has_no_lldb_only_settings() {
        let mut ext = AhoyExtension::new();
        let scenario = ext
            .dap_config_to_scenario(DebugConfig {
                label: "Debug game".to_string(),
                adapter: "GDB".to_string(),
                request: DebugRequest::Launch(LaunchRequest {
                    program: "/work/output/game".to_string(),
                    cwd: Some("/work".to_string()),
                    args: Vec::new(),
                    envs: Vec::new(),
                }),
                stop_on_entry: None,
            })
            .unwrap();
        let config: serde_json::Value = serde_json::from_str(&scenario.config).unwrap();
        assert!(config.get("initCommands").is_none());
        assert!(config.get("sourceLanguages").is_none());
    }

    #[test]
    fn request_kind_distinguishes_launch_and_attach() {
        let mut ext = AhoyExtension::new();
        assert_eq!(
            ext.dap_request_kind("GDB".to_string(), json!({"request": "launch"}))
                .unwrap(),
            StartDebuggingRequestArgumentsRequest::Launch
        );
        assert_eq!(
            ext.dap_request_kind("CodeLLDB".to_string(), json!({"request": "attach"}))
                .unwrap(),
            StartDebuggingRequestArgumentsRequest::Attach
        );
        assert!(ext
            .dap_request_kind("Debugpy".to_string(), json!({}))
            .is_err());
    }
}
