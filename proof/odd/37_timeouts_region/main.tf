resource "aws_db_instance" "a" {
  region              = "eu-west-1"
  identifier          = "x"
  replicate_source_db = "y"
  instance_class      = "db.t3.micro"
  timeouts { create = "60m" }
}
resource "aws_vpc" "v" {
  region     = data.aws_region.now.region
  cidr_block = "10.0.0.0/16"
}
data "aws_region" "now" {}
