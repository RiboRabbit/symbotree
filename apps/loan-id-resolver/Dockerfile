# Standalone Loan ID Resolver. Build from this directory:
#   docker build -t loan-id-resolver .
#   docker run --rm -p 8501:8501 --env-file .env -e HOST=0.0.0.0 loan-id-resolver
FROM python:3.12-slim

WORKDIR /app

COPY pyproject.toml MANIFEST.in requirements.txt README.md ./
COPY app.py loan_id_resolver.py ./
COPY static ./static

RUN pip install --no-cache-dir --upgrade pip \
    && pip install --no-cache-dir .

EXPOSE 8501
ENV HOST=0.0.0.0
ENV PORT=8501

CMD ["loan-id-resolver-serve"]
