variable "name" {
  type = string
}

variable "subnet_ids" {
  type = list(string)
}

resource "aws_s3_bucket" "tiles" {
  bucket = "${var.name}-tiles"
}

resource "aws_s3_bucket" "logs" {
  bucket = "${var.name}-logs"
  acl    = "log-delivery-write"
}

resource "aws_s3_bucket_versioning" "tiles" {
  bucket = aws_s3_bucket.tiles.id

  versioning_configuration {
    status = "Enabled"
  }
}

resource "aws_s3_bucket_public_access_block" "tiles" {
  bucket                  = aws_s3_bucket.tiles.id
  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

output "tiles_bucket" {
  value = aws_s3_bucket.tiles.bucket
}
