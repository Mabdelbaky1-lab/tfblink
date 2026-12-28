variable "name" {
  type = string
}

variable "subnet_id" {
  type = string
}

variable "vpc_id" {
  type = string
}

variable "bucket_name" {
  type = string
}

data "aws_ami" "linux" {
  most_recent = true

  filter {
    name   = "name"
    values = ["al2023-ami-2023.*-x86_64"]
  }
}

resource "aws_instance" "tiles" {
  ami                    = data.aws_ami.linux.id
  instance_type          = "c6i.2xlarge"
  subnet_id              = var.subnet_id
  vpc_security_group_ids = [aws_security_group.tiles.id]
  iam_instance_profile   = aws_iam_instance_profile.tiles.name

  cpu_core_count       = 4
  cpu_threads_per_core = 1

  user_data = templatefile("${path.module}/start.sh", {
    bucket = var.bucket_name
    region = data.aws_region.current.name
  })

  root_block_device {
    volume_size = 80
    volume_type = "gp3"
    encrypted   = true
  }

  tags = {
    Name = "${var.name}-tiles"
  }
}

output "instance_id" {
  value = aws_instance.tiles.id
}
