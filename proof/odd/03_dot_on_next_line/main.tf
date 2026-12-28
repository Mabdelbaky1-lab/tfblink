variable "cfg" { type = object({ net = object({ cidr = string }) }) }
resource "aws_vpc" "a" {
  cidr_block = (
    var.cfg
    .net
    .cidr
  )
}
