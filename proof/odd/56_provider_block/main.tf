provider "aws" {
  region                   = "eu-central-1"
  version                  = "~> 6.0"
  shared_config_files      = ["x"]
  skip_metadata_api_check  = "true"
  assume_role { role_arn = "arn:aws:iam::444455556666:role/x" }
  default_tags { tags = { a = "b" } }
  endpoints { s3 = "http://localhost:4566" }
  ignore_tags { keys = ["x"] }
}
resource "aws_vpc" "v" { cidr_block = "10.0.0.0/16" }
