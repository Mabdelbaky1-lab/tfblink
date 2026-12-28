terraform {
  required_providers {
    amazon = { source = "registry.opentofu.org/hashicorp/aws", version = "6.75.0" }
  }
}
provider "amazon" {
  alias  = "eu"
  region = "eu-west-1"
}
