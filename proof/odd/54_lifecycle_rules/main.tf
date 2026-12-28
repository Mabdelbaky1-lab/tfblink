resource "aws_s3_bucket_lifecycle_configuration" "l" {
  bucket = "x"
  rule {
    id     = "a"
    status = true ? "Enabled" : "Disabled"
    filter {}
    noncurrent_version_expiration { noncurrent_days = "3" }
    transition {
      days          = 30
      storage_class = "GLACIER"
    }
  }
  dynamic "rule" {
    for_each = { b = 1 }
    content {
      id     = rule.key
      status = "Enabled"
      filter { prefix = "x" }
      expiration { days = rule.value }
    }
  }
}
