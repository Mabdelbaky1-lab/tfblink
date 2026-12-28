variable "env" { type = string }
locals {
  sizes = {
    dev  = { type = "t3.micro", disks = [] }
    prod = { type = "m5.large", disks = [{ name = "/dev/sdb", size = 5 }] }
  }
  me   = local.sizes[var.env]
  only = local.sizes["prod"]["disks"][0]["name"]
  t    = [1, "a", { x = [2] }]
}
resource "aws_instance" "a" {
  ami           = "ami-1"
  instance_type = local.me.type
  dynamic "ebs_block_device" {
    for_each = { for d in local.me.disks : d.name => d }
    content {
      device_name = ebs_block_device.key
      volume_size = ebs_block_device.value.size
    }
  }
  tags = { a = local.t[2].x[0], b = local.t.2.x.0, c = local.only }
}
