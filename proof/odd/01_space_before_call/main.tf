variable "names" { type = list(string) }
resource "aws_vpc" "a" {
  count      = length (var.names)
  cidr_block = format ("10.%d.0.0/16", count.index)
}
