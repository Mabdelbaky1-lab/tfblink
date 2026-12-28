resource "aws_s3tables_table_bucket" "a" { name = "harbour-tables" }
data "aws_caller_identity" "x" {}
resource "aws_s3_bucket" "b" {}
resource "aws_s3_bucket_versioning" "v" {
  bucket = aws_s3_bucket.b.bucket
  versioning_configuration { status = "Enabled" }
}
output "x" { value = "${aws_s3_bucket.b.bucket_regional_domain_name}${data.aws_caller_identity.x.account_id}" }
