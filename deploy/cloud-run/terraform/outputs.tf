output "service_name" {
  description = "Cloud Run service name."
  value       = google_cloud_run_v2_service.symbotreed_mcp.name
}

output "region" {
  description = "Deploy region (ADR default us-central1)."
  value       = google_cloud_run_v2_service.symbotreed_mcp.location
}

output "uri" {
  description = "HTTPS service URI for Cursor (CLOUD-1605 will package MCP config)."
  value       = google_cloud_run_v2_service.symbotreed_mcp.uri
}

output "mcp_token_secret_id" {
  description = "Secret Manager secret id for SYMBOTREE_RPC_TOKEN (name only)."
  value       = local.mcp_token_secret_id
}

output "allow_tools" {
  description = "Hosted edge allowlist preset (CLOUD-1604: autonomy-edge)."
  value       = var.allow_tools
}

output "free_tier_knobs" {
  description = "Documented free-tier envelope from CLOUD-1601 ADR."
  value = {
    min_instances   = var.min_instances
    max_instances   = var.max_instances
    cpu             = var.cpu
    memory          = var.memory
    concurrency     = var.concurrency
    timeout_seconds = var.timeout_seconds
    container_port  = var.container_port
    image           = var.image
    health_path     = "/health"
    entrypoint      = "/usr/local/bin/cloud_run_entrypoint.sh"
    allow_tools     = var.allow_tools
  }
}
