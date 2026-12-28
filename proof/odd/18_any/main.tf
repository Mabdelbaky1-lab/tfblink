variable "x" {
  type    = any
  default = {}
}
variable "y" {}
variable "z" { type = map(any) }
resource "aws_instance" "a" {
  ami           = try(var.x.ami, var.y["ami"], "ami-1")
  instance_type = lookup(var.x, "type", var.z.t)
  ebs_optimized = can(var.x.foo.bar) ? var.x.foo.bar : null
  tags          = merge(var.x.tags, { for k, v in var.z : k => v })
  dynamic "ebs_block_device" {
    for_each = try(var.x.disks, [])
    content {
      device_name = ebs_block_device.value.name
      volume_size = try(ebs_block_device.value.size, null)
    }
  }
}
