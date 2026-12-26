        // Research build only. The ordinary backend must succeed first.
        if report["ok"] == true {
            use std::process::{Command, Stdio};
            let fail = |e: std::io::Error| ServerError::new("ToolError", e.to_string());
            let checker = std::env::var_os("RT33_CHECKER")
                .ok_or_else(|| ServerError::new("ToolError", "RT33 checker required"))?;
            let predecessor = self.active_unified(&program.name)?
                .map(|(_, p)| p.publication_inputs()).transpose()?;
            let request = json!({"program":program, "projection":publication, "predecessor":predecessor, "workspace":args.workspace_id,
                "revision":args.expected_revision, "report":report["report"],
                "server":std::env::current_exe().map_err(fail)?});
            let mut child = Command::new("python3").arg("-I").arg(checker)
                .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(fail)?;
            std::io::Write::write_all(&mut child.stdin.take().unwrap(), request.to_string().as_bytes()).map_err(fail)?;
            let result = child.wait_with_output().map_err(fail)?;
            if !result.status.success() || result.stdout != b"ACCEPTED\n" {
                return Err(ServerError::new("VerificationFailed",
                    format!("RT33 {}", String::from_utf8_lossy(&result.stdout).trim())));
            }
        }
