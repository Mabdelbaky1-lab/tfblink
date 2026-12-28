locals {
  a = { for a, b in { x = 1 } : a => { for a in [b] : a => a } }
  b = [for var in [1, 2] : var]
  c = [for path in ["a"] : path]
  d = [for each in [{ key = 1, foo = 2 }] : each.foo]
  e = [for data in [{ x = 1 }] : data.x]
  f = [for self in ["q"] : upper(self)]
  g = [for aws_vpc in [{ id = 1 }] : aws_vpc.id]
}
resource "aws_vpc" "v" { cidr_block = "10.0.${local.b[0]}.0/24" }
