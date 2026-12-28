resource "aws_vpc" "n" {
  for_each   = local.v
  cidr_block = each.value
}
locals { v = { a = "10.0.0.0/16", b = "10.1.0.0/16" } }
moved {
  from = aws_vpc.o[0]
  to   = aws_vpc.n["a"]
}
import {
  for_each = local.v
  to       = aws_vpc.n[each.key]
  id       = "vpc-${each.key}"
}
removed {
  from = aws_instance.gone
  lifecycle { destroy = false }
  provisioner "local-exec" {
    when    = destroy
    command = "echo ${self.id}"
  }
}
import {
  to = aws_vpc.n["b"]
  identity = { id = "vpc-1" }
}
