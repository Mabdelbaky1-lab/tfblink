variable "region" {
  type        = string
  description = "Where the map lives."
  default     = "eu-west-1"
}

variable "stage" {
  type        = string
  description = "test or live."
}

variable "zones" {
  type        = list(string)
  description = "Availability zones for the subnets."
}

variable "domain" {
  type        = string
  description = "The address of the map."
}

locals {
  name = "harbour-map-${var.stage}"
  tags = {
    project = "harbour-map"
    stage   = var.stage
  }
}
