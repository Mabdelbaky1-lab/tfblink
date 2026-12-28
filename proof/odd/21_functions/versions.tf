terraform {
  required_providers {
    terraform = { source = "terraform.io/builtin/terraform" }
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.0"
    }
  }
}
