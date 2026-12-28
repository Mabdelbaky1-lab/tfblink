data "aws_route53_zone" "web" {
  name = var.domain
}

resource "aws_acm_certificate" "web" {
  domain_name       = "map.${var.domain}"
  validation_method = "DNS"
}

resource "aws_route53_record" "proof" {
  for_each = {
    for o in aws_acm_certificate.web.domain_validation_options : o.domain_name => o
  }

  zone_id = data.aws_route53_zone.web.zone_id
  name    = each.value.resource_record_name
  type    = each.value.resource_record_type
  records = [each.value.resource_record_value]
  ttl     = 60
}

resource "aws_acm_certificate_validation" "web" {
  certificate_arn         = aws_acm_certificate.web.arn
  validation_record_fqdns = [for r in aws_route53_record.proof : r.fqdn]
}

resource "aws_route53_record" "web" {
  zone_id = data.aws_route53_zone.web.zone_id
  name    = "map.${var.domain}"
  type    = "A"

  alias {
    name                   = aws_lb.web.dns_name
    zone_id                = aws_lb.web.zone_id
    evaluate_target_health = true
  }
}

output "address" {
  value = "https://${aws_route53_record.web.name}"
}
