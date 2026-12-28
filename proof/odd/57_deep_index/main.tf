resource "aws_ecs_service" "s" {
  name = "x"
  load_balancer {
    container_name = "a"
    container_port = 80
  }
  lifecycle { ignore_changes = [desired_count, load_balancer, task_definition, capacity_provider_strategy] }
}
resource "aws_cloudfront_distribution" "d" {
  enabled = true
  origin {
    domain_name = aws_s3_bucket.b.bucket_regional_domain_name
    origin_id   = local.o
    custom_origin_config {
      http_port              = 80
      https_port             = 443
      origin_protocol_policy = "https-only"
      origin_ssl_protocols   = ["TLSv1.2"]
    }
  }
  default_cache_behavior {
    allowed_methods        = ["GET", "HEAD"]
    cached_methods         = ["GET"]
    target_origin_id       = local.o
    viewer_protocol_policy = "https-only"
  }
  restrictions {
    geo_restriction { restriction_type = "none" }
  }
  viewer_certificate { cloudfront_default_certificate = true }
}
resource "aws_s3_bucket" "b" { bucket_prefix = "x" }
locals { o = "o" }
output "a" { value = aws_cloudfront_distribution.d.viewer_certificate[0].acm_certificate_arn }
output "b" { value = aws_cloudfront_distribution.d.default_cache_behavior.0.target_origin_id }
output "c" { value = [for o in aws_cloudfront_distribution.d.origin : o.custom_origin_config[0].http_port] }
output "d" { value = aws_cloudfront_distribution.d.origin.*.domain_name }
output "e" { value = one(aws_cloudfront_distribution.d.origin[*].custom_origin_config[*].http_port) }
