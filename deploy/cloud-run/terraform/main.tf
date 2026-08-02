# CLOUD-1603 / CLOUD-1604 — Google Cloud Run MCP edge service skeleton.
#
# Implements CLOUD-1601 ADR free-tier envelope:
#   region=us-central1, cpu=1, memory=512Mi, min_instances=0,
#   concurrency≈20, timeout≤60s, no privileged/eBPF.
#
# CLOUD-1604 wires Secret Manager → SYMBOTREE_RPC_TOKEN env injection and
# defaults SYMBOTREE_ALLOW_TOOLS=autonomy-edge (ADR D6/D7/D8).
#
# Prefer GHCR image pull (CLOUD-1602). Hub remains optional.
#
# Usage (operator; requires gcloud/terraform auth outside this repo):
#   cd deploy/cloud-run/terraform
#   terraform init
#   terraform plan \
#     -var="project_id=$GCP_PROJECT" \
#     -var="image=ghcr.io/<owner>/symbotree:<tag>"
#
# Never commit GCP keys, Docker Hub PATs, or MCP tokens.

terraform {
  required_version = ">= 1.5.0"
  required_providers {
    google = {
      source  = "hashicorp/google"
      version = ">= 5.0"
    }
  }
}

provider "google" {
  project = var.project_id
  region  = var.region
}

# Secret Manager shell for the MCP bearer (CLOUD-1604 / ADR D8).
# Operators add secret versions offline (gcloud secrets versions add … --data-file=-).
# This resource never embeds plaintext token values.
resource "google_secret_manager_secret" "mcp_rpc_token" {
  count     = var.create_mcp_token_secret ? 1 : 0
  secret_id = var.mcp_token_secret_id
  replication {
    auto {}
  }
  labels = {
    purpose = "symbotree-mcp-bearer"
    ticket  = "cloud-1604"
  }
}

locals {
  mcp_token_secret_id = var.create_mcp_token_secret ? google_secret_manager_secret.mcp_rpc_token[0].secret_id : var.mcp_token_secret_id
}

resource "google_cloud_run_v2_service" "symbotreed_mcp" {
  name     = var.service_name
  location = var.region
  ingress  = var.ingress

  template {
    scaling {
      min_instance_count = var.min_instances
      max_instance_count = var.max_instances
    }

    timeout = "${var.timeout_seconds}s"

    containers {
      # Prefer ghcr.io/<owner>/symbotree:<tag> (CLOUD-1601 D1 / CLOUD-1602).
      image = var.image

      # Cloud Run-ready entrypoint (binds 0.0.0.0:$PORT).
      command = ["/usr/local/bin/cloud_run_entrypoint.sh"]

      ports {
        container_port = var.container_port
      }

      resources {
        limits = {
          cpu    = var.cpu
          memory = var.memory
        }
        cpu_idle          = true
        startup_cpu_boost = true
      }

      env {
        name  = "SYMBOTREE_ALLOW_TOOLS"
        value = var.allow_tools
      }

      # CLOUD-1604: MCP bearer from Secret Manager (name/version only in IaC).
      env {
        name = "SYMBOTREE_RPC_TOKEN"
        value_source {
          secret_key_ref {
            secret  = local.mcp_token_secret_id
            version = var.mcp_token_secret_version
          }
        }
      }

      startup_probe {
        http_get {
          path = "/health"
          port = var.container_port
        }
        initial_delay_seconds = 0
        timeout_seconds       = 5
        period_seconds        = 5
        failure_threshold     = 6
      }

      liveness_probe {
        http_get {
          path = "/health"
          port = var.container_port
        }
        timeout_seconds   = 5
        period_seconds    = 30
        failure_threshold = 3
      }
    }

    max_instance_request_concurrency = var.concurrency
  }

  traffic {
    type    = "TRAFFIC_TARGET_ALLOCATION_TYPE_LATEST"
    percent = 100
  }

  depends_on = [google_secret_manager_secret.mcp_rpc_token]
}

# Grant the Cloud Run runtime SA permission to read the MCP token secret.
data "google_project" "current" {
  project_id = var.project_id
}

resource "google_secret_manager_secret_iam_member" "mcp_token_accessor" {
  secret_id = local.mcp_token_secret_id
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${data.google_project.current.number}-compute@developer.gserviceaccount.com"
}

# App-layer Bearer auth is mandatory (AUTONOMY-1502 / ADR D7). Cloud Run IAM
# may still allow unauthenticated invokers so Cursor can reach the HTTPS URL;
# the daemon rejects missing/invalid tokens with HTTP 401.
resource "google_cloud_run_v2_service_iam_member" "public_invoker" {
  project  = var.project_id
  location = google_cloud_run_v2_service.symbotreed_mcp.location
  name     = google_cloud_run_v2_service.symbotreed_mcp.name
  role     = "roles/run.invoker"
  member   = "allUsers"
}
