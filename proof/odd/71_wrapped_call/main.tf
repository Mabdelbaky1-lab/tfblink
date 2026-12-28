variable "x" {
  type = map(object
    ({
      a = string
    })
  )
  default = {}
}
locals {
  y = (upper
    ("a"))
}
resource "aws_vpc" "v" { cidr_block = local.y }
