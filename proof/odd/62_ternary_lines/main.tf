variable "a" { default = null }
locals {
  x = var.a != null ? {
    n = 1
  } : {
    n = 2
  }
  y = [
    for k, v in {
      a = 1
    }
    : v
    if v > 0
  ]
  z = {
    for k in ["a"]
    : k
    => k
    ...
  }
  w = merge(
    { a = 1 },
    var.a == null ? {} : { b = 2 },
  )
}
resource "aws_vpc" "v" { cidr_block = local.x.n }
