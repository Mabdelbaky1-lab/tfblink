variable "on" { type = bool }
resource "aws_vpc" "a" {
  cidr_block = "10.0.0.0/16"
  lifecycle { enabled = var.on }
}
output "x" { value = aws_vpc.a != null ? aws_vpc.a.id : "" }
module "m" {
  source = "./m"
  lifecycle { enabled = var.on }
}
output "z" { value = module.m.id }
