# The delivery server image. Build from the repository root: docker build -f server/Dockerfile .
FROM python:3.13-slim

ENV PYTHONDONTWRITEBYTECODE=1 PYTHONUNBUFFERED=1 \
    DELIVERY_HOST=0.0.0.0 DELIVERY_PORT=8443

WORKDIR /app
COPY protocol/python ./protocol
COPY server/pyproject.toml server/README.md ./server/
COPY server/src ./server/src
RUN pip install --no-cache-dir ./protocol ./server && rm -rf /app/*
# The verifier is a submodule folder, not a package.
COPY server/avf-attestation/avf_attestation /opt/avf/avf_attestation
ENV PYTHONPATH=/opt/avf

USER 65532:65532
EXPOSE 8443

# /health reveals nothing, so the check skips certificate verification on loopback.
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD python -c "import ssl, urllib.request as u; c = ssl.create_default_context(); c.check_hostname = False; c.verify_mode = ssl.CERT_NONE; u.urlopen('https://127.0.0.1:8443/health', timeout=2, context=c)"

CMD ["python", "-m", "model_delivery_server"]
