# CLOUD-1603 / CLOUD-1604 — Cloud Run free-tier knobs + Secret Manager refs
# (CLOUD-1601 ADR D4/D5/D7/D8). No secret *values* are stored here.

variable "project_id" {
  description = "GCP project ID (operator-provided; never commit credentials)."
  type        = string
}

variable "region" {
  description = "Cloud Run region (ADR default: us-central1)."
  type        = string
  default     = "us-central1"
}

variable "service_name" {
  description = "Cloud Run service name for the Cursor MCP edge."
  type        = string
  default     = "symbotreed-mcp"
}

variable "image" {
  description = "Container image. Prefer GHCR (CLOUD-1601/1602); Hub optional."
  type        = string
  # Placeholder — replace with ghcr.io/<owner>/symbotree:<tag> at apply time.
  default     = "ghcr.io/OWNER/symbotree:latest"
}

variable "cpu" {
  description = "vCPU allocation (ADR: 1 vCPU)."
  type        = string
  default     = "1"
}

variable "memory" {
  description = "Memory allocation (ADR: 512Mi default; bump to 1–2Gi if OOM)."
  type        = string
  default     = "512Mi"
}

variable "min_instances" {
  description = "Minimum instances (ADR: 0 = scale-to-zero / free-tier friendly)."
  type        = number
  default     = 0
}

variable "max_instances" {
  description = "Maximum instances (keep modest for interactive Cursor use)."
  type        = number
  default     = 3
}

variable "concurrency" {
  description = "Max concurrent requests per instance (ADR: 10–40)."
  type        = number
  default     = 20
}

variable "timeout_seconds" {
  description = "Request timeout (ADR: ≤60s; prefer 30–60)."
  type        = number
  default     = 60
}

variable "container_port" {
  description = "Container listen port (Cloud Run injects PORT to match)."
  type        = number
  default     = 8080
}

variable "allow_tools" {
  description = "SYMBOTREE_ALLOW_TOOLS preset for the hosted edge (CLOUD-1604: autonomy-edge)."
  type        = string
  default     = "autonomy-edge"
}

variable "mcp_token_secret_id" {
  description = "Secret Manager secret id for the MCP bearer (name only; never the value)."
  type        = string
  default     = "symbotree-mcp-rpc-token"
}

variable "mcp_token_secret_version" {
  description = "Secret Manager version to inject as SYMBOTREE_RPC_TOKEN (usually latest)."
  type        = string
  default     = "latest"
}

variable "create_mcp_token_secret" {
  description = "When true, create an empty Secret Manager secret shell (operator adds versions offline)."
  type        = bool
  default     = true
}

variable "ingress" {
  description = "Cloud Run ingress (ADR: all + strong app-layer Bearer token)."
  type        = string
  default     = "INGRESS_TRAFFIC_ALL"
}
