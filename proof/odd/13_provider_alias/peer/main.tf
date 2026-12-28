terraform {
  required_providers {
    aws = {
      source                = "hashicorp/aws"
      version               = ">= 6.0"
      configuration_aliases = [aws.peer]
    }
  }
}
data "aws_region" "x" { provider = aws.peer }
output "r" { value = data.aws_region.x.region }
