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
resource "aws_vpc" "v" {
  cidr_block = "10.0.0.0/16"
  tags       = { y = local.y }
}
