variable "o" {
  type = object({
    "a"  = string, # x
    b    = optional(any)
    list = optional(list(any), [])
    t    = tuple([string, number]),
    e    = set(object({}))
    m    = map(object({ x = any }))
  })
  default = null
}
variable "t" { type = tuple([string, bool]) }
resource "aws_vpc" "a" {
  count                = var.t[1] ? 1 : 0
  cidr_block           = var.o.t[0]
  enable_dns_support   = var.o.t.1 == 1
  enable_dns_hostnames = tostring(var.t[1])
  tags = {
    a = var.o.b.whatever.deep[0]
    b = var.o.list[0].x.y
    c = var.o.m["q"].x.z
    d = length(var.o.e)
  }
}
