variable "own" { type = bool }
resource "aws_vpc" "own" {
  count      = var.own ? 1 : 0
  cidr_block = "10.0.0.0/16"
}
data "aws_vpc" "other" {
  count = var.own ? 0 : 1
  id    = "vpc-1"
}
locals {
  vpc = var.own ? aws_vpc.own[0] : data.aws_vpc.other[0]
  v2  = one(concat(aws_vpc.own, data.aws_vpc.other))
  v3  = try(aws_vpc.own[0], data.aws_vpc.other[0], null)
  v4  = coalescelist(aws_vpc.own.*.id, data.aws_vpc.other.*.id)[0]
}
resource "aws_subnet" "a" {
  vpc_id     = local.vpc.id
  cidr_block = cidrsubnet(local.v2.cidr_block, 8, 1)
}
output "v3" { value = local.v3.arn }
output "v4" { value = local.v4 }
