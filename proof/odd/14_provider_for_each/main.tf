variable "regions" { default = ["eu-west-1", "us-east-1"] }
provider "aws" { region = "eu-west-1" }
provider "aws" {
  alias    = "by"
  for_each = toset(var.regions)
  region   = each.value
}
resource "aws_vpc" "a" {
  for_each   = toset(var.regions)
  provider   = aws.by[each.key]
  cidr_block = "10.0.0.0/16"
}
