variable "n" { type = number }
locals {
  a = 1.5e3
  b = 0.5
  c = -var.n
  d = 5 % 2
  e = !true
  f = -(1 + 2) * 3
  g = 1 < 2 == true
  h = 1.6e1
}
resource "aws_vpc" "a" { cidr_block = "10.0.0.0/${local.h}" }
