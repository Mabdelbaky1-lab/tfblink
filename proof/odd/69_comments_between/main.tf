resource "aws_vpc" "v" {
  cidr_block = join(".", [ # a
    "10", /* b */ "0", // c
    # d
    "0", "0/16" # e
  ])
  tags = merge( # x
    { a = 1 }, # y
  )
}
locals {
  a = { # k
    # only a comment
  }
  b = [
    # nothing
  ]
  c = {}
}
