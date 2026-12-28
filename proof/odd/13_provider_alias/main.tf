provider "aws" { region = "eu-west-1" }
provider "aws" {
  alias  = "us"
  region = "us-east-1"
}
resource "aws_vpc" "a" {
  provider   = aws.us
  cidr_block = "10.0.0.0/16"
}
resource "aws_vpc" "b" {
  provider   = aws
  cidr_block = "10.0.0.0/16"
}
module "peer" {
  source    = "./peer"
  providers = { aws = aws, aws.peer = aws.us }
}
