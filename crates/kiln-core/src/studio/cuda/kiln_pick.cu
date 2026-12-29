#include <cuda_runtime.h>
#include <math_constants.h>

namespace {
constexpr int parts = 64;

struct Pick {
    float score;
    int id;

    __device__ void offer(float value, int token) {
        if (value > score || (value == score && token < id)) {
            score = value;
            id = token;
        }
    }

    __device__ void reduce() {
        for (int step = 16; step; step >>= 1) {
            float other = __shfl_down_sync(0xffffffff, score, step);
            int token = __shfl_down_sync(0xffffffff, id, step);
            offer(other, token);
        }
    }
};

__global__ void shortlist(const float* logits, int width, int* picks) {
    const auto row = logits + size_t(blockIdx.y) * width;
    Pick best{-CUDART_INF_F, -1};
    for (int i = blockIdx.x * blockDim.x + threadIdx.x; i < width; i += parts * blockDim.x)
        best.offer(row[i], i);
    best.reduce();
    __shared__ Pick winners[8];
    const int lane = threadIdx.x % 32;
    if (!lane) winners[threadIdx.x / 32] = best;
    __syncthreads();
    if (threadIdx.x < 32) {
        Pick winner{-CUDART_INF_F, -1};
        if (lane < 8) winner = winners[lane];
        winner.reduce();
        if (!lane) picks[blockIdx.y * parts + blockIdx.x] = winner.id;
    }
}

__global__ void select_token(const float* logits, int width, const int* picks, int* out) {
    const auto row = logits + size_t(blockIdx.x) * width;
    Pick best{-CUDART_INF_F, -1};
    for (int i = threadIdx.x; i < parts; i += 32) {
        const int id = picks[blockIdx.x * parts + i];
        if (id >= 0) best.offer(row[id], id);
    }
    best.reduce();
    if (!threadIdx.x) out[blockIdx.x] = best.id < 0 ? 0 : best.id;
}
}

void kiln_pick(const float* logits, int rows, int width, int* scratch, int* out, cudaStream_t stream) {
    shortlist<<<dim3(parts, rows), 256, 0, stream>>>(logits, width, scratch);
    select_token<<<rows, 32, 0, stream>>>(logits, width, scratch, out);
}
