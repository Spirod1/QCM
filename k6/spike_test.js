/**
 * K6 Spike Test (CDC §22)
 * 
 * Tests system behavior under sudden load spikes.
 * Purpose: Verify system can handle burst traffic and recover gracefully.
 */

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

// Custom metrics
const errorRate = new Rate('errors');
const responseTime = new Trend('response_time');

// Test configuration
export const options = {
    stages: [
        { duration: '10s', target: 50 },    // Baseline: ramp to 50 users
        { duration: '30s', target: 50 },    // Stay at baseline
        { duration: '10s', target: 1000 },  // SPIKE: jump to 1000 users
        { duration: '1m', target: 1000 },   // Sustain spike for 1 minute
        { duration: '10s', target: 50 },    // Drop back to baseline
        { duration: '30s', target: 50 },    // Recover at baseline
        { duration: '10s', target: 0 },     // Ramp down
    ],
    thresholds: {
        http_req_duration: ['p(99)<2000', 'p(95)<1500'], // Relaxed during spike
        http_req_failed: ['rate<0.05'], // Allow 5% error rate during spike
        errors: ['rate<0.05'],
    },
};

// Test configuration
const BASE_URL = __ENV.BASE_URL || 'http://localhost:8080';

// Lightweight endpoints for spike test
const endpoints = [
    '/healthz',
    '/readyz',
    '/metrics',
];

export function setup() {
    console.log('Starting spike test...');
    console.log(`Base URL: ${BASE_URL}`);
    console.log('Spike: 50 → 1000 users in 10 seconds');
}

export default function () {
    // Randomly select endpoint
    const endpoint = endpoints[Math.floor(Math.random() * endpoints.length)];
    
    const startTime = Date.now();
    const res = http.get(`${BASE_URL}${endpoint}`);
    const duration = Date.now() - startTime;
    
    responseTime.add(duration);
    
    const isOk = check(res, {
        'status is 200': (r) => r.status === 200,
        'response time < 2000ms': () => duration < 2000,
    });
    
    errorRate.add(!isOk);
    
    // Very short sleep to maximize load
    sleep(0.1);
}

export function teardown(data) {
    console.log('Spike test completed.');
}
