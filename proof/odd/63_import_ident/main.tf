import {
  to = module.m.aws_vpc.v[0]
  id = "x"
}
import {
  to       = aws_vpc.w
  provider = aws.eu
  identity = { id = "x", region = data.aws_region.r.region }
}
resource "aws_vpc" "w" {
  provider   = aws.eu
  cidr_block = "10.0.0.0/16"
}
provider "aws" {
  alias  = "eu"
  region = "eu"
}
data "aws_region" "r" {}
module "m" { source = "./m" }
