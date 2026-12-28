resource "aws_db_instance" "d" {
  instance_class = "x"
  engine = "oracle"
  allocated_storage = 1
  character_set_name = "AL32UTF8"
  snapshot_identifier = null
}
data "aws_ami" "a" {
  most_recent = true
  dynamic "filter" {
    for_each = { "owner-id" = ["1"] }
    content {
      name   = filter.key
      values = filter.value
    }
  }
}
data "aws_ami" "b" {
  most_recent = true
  owners      = ["self"]
}
data "aws_ami" "c" {
  most_recent         = true
  allow_unsafe_filter = true
}
data "aws_ami" "d" {
  most_recent = true
  filter {
    name   = "image-id"
    values = ["ami-1"]
  }
}
data "aws_ami" "e" { most_recent = false }
