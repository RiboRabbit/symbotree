# CLOUD-1603 — Google Cloud Run MCP edge service skeleton.
#
# Implements CLOUD-1601 ADR free-tier envelope:
#   region=us-central1, cpu=1, memory=512Mi, min_instances=0,
#   concurrency≈20, timeout≤60s, no privileged/eBPF.
#
# Prefer GHCR image pull (CLOUD-1602). Hub remains optional.
# MCP bearer token injection via Secret Manager is CLOUD-1604 — not wired here.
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

      # CLOUD-1604 will add SYMBOTREE_RPC_TOKEN from Secret Manager.
      # Do not put plaintext tokens in terraform.tfvars or the repo.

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
