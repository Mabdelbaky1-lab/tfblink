terraform {
  required_version = ">= 1.0"
  required_providers { aws = ">= 5.0, != 5.71.0" }
  backend "s3" {}
  cloud { workspaces { name = "x" } }
}
