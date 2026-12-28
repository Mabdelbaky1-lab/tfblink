check "health" {
  data "aws_vpc" "v" { id = "vpc-1" }
  assert {
    condition     = data.aws_vpc.v.cidr_block != "" && alltrue([for s in data.aws_vpc.v.cidr_block_associations : s.state == "associated"])
    error_message = "x ${data.aws_vpc.v.id}"
  }
}
resource "aws_vpc" "a" {
  cidr_block = "10.0.0.0/16"
  lifecycle {
    precondition {
      condition     = terraform.workspace != "x"
      error_message = "no"
    }
    postcondition {
      condition     = self.enable_dns_support
      error_message = "no"
    }
    replace_triggered_by = [terraform_data.t, terraform_data.t.output, aws_eip.e[0].id]
  }
}
resource "terraform_data" "t" { input = 1 }
resource "aws_eip" "e" { count = 1 }
