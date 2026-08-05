# MCPOPS-3001 | Local CI failure → heal queue ingest

**Status:** CANCELLED  
**Reason:** cinf / local act CI discontinued. Live private-plane MCP is **tinf**
only. See `docs/project-files/10-ciops/DISCONTINUED.md` and retargeted
`MCPOPS-3000`.

Historical note: this ticket bridged failed `run_local_ci` runs into
`ingest_heal_queue` via `local_ci_run_id` / `.symbotree-local-ci-failure.json`.
That path is not an active gate. Do not extend local-CI ingest for new work;
prefer heal-queue ingest from CircleCI / soak / SAST / telemetry on **tinf**.
