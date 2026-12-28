variable "v" {
  type       = string
  const      = true
  default    = "./m"
  deprecated = "use w"
}
module "m" { source = var.v }
output "o" {
  value      = module.m.anything
  deprecated = "x"
}
resource "aws_vpc" "a" { cidr_block = "10.0.0.0/16" }
