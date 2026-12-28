/* a */ resource /* b */ "aws_vpc" "a" /* c */ { # d
  // e
  cidr_block /* f */ = /* g */ "10.0.0.0/16" // h
  tags = { /* i */ a = 1, # j
    b : 2, "c" = 3 /* k */ }
}
variable "x" {}
output "y" { value = (var.x # z
  ) }
